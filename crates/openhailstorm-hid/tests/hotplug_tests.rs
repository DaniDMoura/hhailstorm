use std::fs;
use std::time::Duration;

use openhailstorm_hid::hidraw::find_sysfs_control_hidraw_in;
use openhailstorm_hid::hotplug::{
    HotplugEvent, HotplugWatcher, SysfsPollWatcher, parse_kobject_uevent,
};
use openhailstorm_hid::mock::MockHotplug;
use openhailstorm_hid::transport::{UDEV_RULE, UDEV_RULE_FILENAME, UdevDiagnostic};
use tempfile::TempDir;

#[test]
fn parse_kobject_uevent_filters_hidraw_add_and_remove() {
    let add_payload = b"add@/devices/pci0000:00/hidraw/hidraw6\0\
ACTION=add\0\
DEVPATH=/devices/pci0000:00/hidraw/hidraw6\0\
SUBSYSTEM=hidraw\0\
DEVNAME=hidraw6\0\
SEQNUM=42\0";
    assert_eq!(
        parse_kobject_uevent(add_payload),
        Some(HotplugEvent::Added {
            devnode: Some("/dev/hidraw6".to_string())
        })
    );

    let remove_payload = b"remove@/devices/pci0000:00/hidraw/hidraw6\0\
ACTION=remove\0\
SUBSYSTEM=hidraw\0\
DEVNAME=hidraw6\0";
    assert_eq!(
        parse_kobject_uevent(remove_payload),
        Some(HotplugEvent::Removed {
            devnode: Some("/dev/hidraw6".to_string())
        })
    );

    // Non-hidraw subsystems and non-add/remove actions are ignored
    let usb_payload = b"add@/devices/usb\0ACTION=add\0SUBSYSTEM=usb\0DEVNAME=bus/usb/001/002\0";
    assert_eq!(parse_kobject_uevent(usb_payload), None);

    let change_payload =
        b"change@/devices/hidraw6\0ACTION=change\0SUBSYSTEM=hidraw\0DEVNAME=hidraw6\0";
    assert_eq!(parse_kobject_uevent(change_payload), None);
}

#[test]
fn parse_kobject_uevent_supports_libudev_group2_header_packets() {
    let props = b"ACTION=add\0SUBSYSTEM=hidraw\0DEVNAME=hidraw6\0";
    let mut packet = Vec::new();
    packet.extend_from_slice(b"libudev\0"); // 0..8 magic
    packet.extend_from_slice(&0xFEED_CAFEu32.to_be_bytes()); // 8..12 magic_num
    packet.extend_from_slice(&40u32.to_ne_bytes()); // 12..16 header_size
    packet.extend_from_slice(&40u32.to_ne_bytes()); // 16..20 properties_off
    packet.extend_from_slice(&(props.len() as u32).to_ne_bytes()); // 20..24 properties_len
    packet.extend_from_slice(&[0u8; 16]); // 24..40 filter hashes/bloom
    packet.extend_from_slice(props);

    assert_eq!(
        parse_kobject_uevent(&packet),
        Some(HotplugEvent::Added {
            devnode: Some("/dev/hidraw6".to_string())
        })
    );

    // Truncated libudev header returns None safely
    assert_eq!(parse_kobject_uevent(b"libudev\0short"), None);
}

#[test]
fn sysfs_poll_watcher_detects_hidraw_add_and_remove() {
    let dir = TempDir::new().unwrap();
    let mut watcher =
        SysfsPollWatcher::with_root(dir.path().to_path_buf(), Duration::from_millis(5));

    // Initial poll with empty directory yields no event
    assert_eq!(watcher.next_event(Duration::from_millis(10)).unwrap(), None);

    // Creating hidraw6 directory emits Added
    fs::create_dir(dir.path().join("hidraw6")).unwrap();
    let added = watcher
        .next_event(Duration::from_millis(100))
        .unwrap()
        .expect("expected Added event");
    assert_eq!(
        added,
        HotplugEvent::Added {
            devnode: Some("/dev/hidraw6".to_string())
        }
    );

    // Removing hidraw6 directory emits Removed
    fs::remove_dir(dir.path().join("hidraw6")).unwrap();
    let removed = watcher
        .next_event(Duration::from_millis(100))
        .unwrap()
        .expect("expected Removed event");
    assert_eq!(
        removed,
        HotplugEvent::Removed {
            devnode: Some("/dev/hidraw6".to_string())
        }
    );
}

#[test]
fn mock_hotplug_delivers_synthetic_events_and_closes_when_controller_drops() {
    let (mut watcher, controller) = MockHotplug::new();
    assert_eq!(watcher.next_event(Duration::from_millis(5)).unwrap(), None);

    controller.emit_added(Some("/dev/hidraw6".to_string()));
    assert_eq!(
        watcher.next_event(Duration::from_millis(50)).unwrap(),
        Some(HotplugEvent::Added {
            devnode: Some("/dev/hidraw6".to_string())
        })
    );

    controller.emit_removed(Some("/dev/hidraw6".to_string()));
    assert_eq!(
        watcher.next_event(Duration::from_millis(50)).unwrap(),
        Some(HotplugEvent::Removed {
            devnode: Some("/dev/hidraw6".to_string())
        })
    );

    drop(controller);
    assert!(watcher.next_event(Duration::from_millis(50)).is_err());
}

#[test]
fn sysfs_inspection_finds_only_hailstorm_interface_2() {
    let dir = TempDir::new().unwrap();
    let sysfs_hidraw = dir.path().join("sys_class_hidraw");
    fs::create_dir_all(&sysfs_hidraw).unwrap();

    // Create interface 0 (boot keyboard) — must NOT be picked
    let iface0_hid = dir.path().join("usb/1-2:1.0/0003:4A4C:E987.0001");
    fs::create_dir_all(&iface0_hid).unwrap();
    fs::write(dir.path().join("usb/1-2:1.0/bInterfaceNumber"), "00\n").unwrap();
    fs::write(
        iface0_hid.join("uevent"),
        "DRIVER=hid-generic\nHID_ID=0003:00004A4C:0000E987\n",
    )
    .unwrap();
    fs::create_dir_all(sysfs_hidraw.join("hidraw4")).unwrap();
    std::os::unix::fs::symlink(&iface0_hid, sysfs_hidraw.join("hidraw4/device")).unwrap();

    // Create interface 2 (vendor control) — MUST be picked
    let iface2_hid = dir.path().join("usb/1-2:1.2/0003:4A4C:E987.0003");
    fs::create_dir_all(&iface2_hid).unwrap();
    fs::write(dir.path().join("usb/1-2:1.2/bInterfaceNumber"), "02\n").unwrap();
    fs::write(
        iface2_hid.join("uevent"),
        "DRIVER=hid-generic\nHID_ID=0003:00004A4C:0000E987\n",
    )
    .unwrap();
    fs::create_dir_all(sysfs_hidraw.join("hidraw6")).unwrap();
    std::os::unix::fs::symlink(&iface2_hid, sysfs_hidraw.join("hidraw6/device")).unwrap();

    assert_eq!(
        find_sysfs_control_hidraw_in(&sysfs_hidraw),
        Some("/dev/hidraw6".to_string())
    );
}

#[test]
fn udev_diagnostic_command_embeds_canonical_rule_and_filename() {
    let diag = UdevDiagnostic::new("/dev/hidraw6");
    assert_eq!(
        diag.udev_rule,
        r#"SUBSYSTEM=="hidraw", ATTRS{idVendor}=="4a4c", ATTRS{idProduct}=="e987", MODE="0660", TAG+="uaccess""#
    );
    assert_eq!(diag.udev_rule, UDEV_RULE);
    let cmd = diag.setup_command();
    assert!(cmd.contains(UDEV_RULE));
    assert!(cmd.contains(UDEV_RULE_FILENAME));
    assert!(cmd.contains("udevadm"));
}
