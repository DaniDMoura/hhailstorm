use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use image::{GenericImageView, ImageFormat};
use openhailstorm::assets::{APP_ICON_PNG, APP_ID, APP_VERSION, window_icon};
use openhailstorm::platform::SingleInstanceLock;
use openhailstorm_hid::transport::{UDEV_RULE, UDEV_RULE_FILENAME};
use tempfile::TempDir;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("resolve repository root")
}

fn run_print_udev_rule(xdg_runtime_dir: Option<&Path>) -> std::process::Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_openhailstorm"));
    cmd.arg("--print-udev-rule")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY");
    if let Some(dir) = xdg_runtime_dir {
        cmd.env("XDG_RUNTIME_DIR", dir);
    }
    cmd.output().expect("spawn openhailstorm --print-udev-rule")
}

#[test]
fn print_udev_rule_prints_canonical_rule_and_exits_zero_without_gui_or_lock_conflict() {
    let runtime_dir = TempDir::new().unwrap();
    let lock_path = runtime_dir.path().join("openhailstorm.lock");
    let _held = SingleInstanceLock::acquire_at(&lock_path).expect("hold primary lock");

    let output = run_print_udev_rule(Some(runtime_dir.path()));

    assert_eq!(
        output.status.code(),
        Some(0),
        "expected exit 0, stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.stderr.is_empty(),
        "expected empty stderr, got: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        stdout,
        "SUBSYSTEM==\"hidraw\", ATTRS{idVendor}==\"4a4c\", ATTRS{idProduct}==\"e987\", MODE=\"0660\", TAG+=\"uaccess\"\n"
    );
    assert_eq!(stdout.trim_end(), UDEV_RULE);
}

#[test]
fn packaged_udev_rule_matches_cli_output_byte_for_byte() {
    let rule_path = repo_root().join("packaging/linux").join(UDEV_RULE_FILENAME);
    let rule_bytes = fs::read(&rule_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", rule_path.display()));

    let output = run_print_udev_rule(None);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        rule_bytes,
        output.stdout,
        "{} must match `openhailstorm --print-udev-rule` byte-for-byte",
        rule_path.display()
    );
}

#[test]
fn desktop_entry_declares_reverse_dns_identity() {
    let desktop_path = repo_root()
        .join("packaging/linux")
        .join(format!("{APP_ID}.desktop"));
    let content = fs::read_to_string(&desktop_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", desktop_path.display()));

    for expected in [
        "Type=Application",
        "Name=Open Hailstorm",
        "Exec=openhailstorm",
        &format!("Icon={APP_ID}"),
        &format!("StartupWMClass={APP_ID}"),
    ] {
        assert!(
            content.lines().any(|line| line == expected),
            "expected line `{expected}` in {}",
            desktop_path.display()
        );
    }
}

#[test]
fn hicolor_icons_exist_and_decode_to_exact_dimensions() {
    let hicolor = repo_root().join("packaging/linux/icons/hicolor");
    for size in [32u32, 48, 64, 128, 256, 512] {
        let icon_path = hicolor
            .join(format!("{size}x{size}/apps"))
            .join(format!("{APP_ID}.png"));
        let bytes = fs::read(&icon_path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", icon_path.display()));
        let img = image::load_from_memory_with_format(&bytes, ImageFormat::Png)
            .unwrap_or_else(|e| panic!("failed to decode PNG {}: {e}", icon_path.display()));
        assert_eq!(
            img.dimensions(),
            (size, size),
            "unexpected icon dimensions for {}",
            icon_path.display()
        );
    }

    let scalable_dir = hicolor.join("scalable");
    assert!(
        !scalable_dir.exists(),
        "raster-only hicolor theme must not ship legacy scalable SVG directory at {}",
        scalable_dir.display()
    );
}

#[test]
fn embedded_window_icon_matches_128_hicolor_png_and_decodes() {
    let icon_path = repo_root()
        .join("packaging/linux/icons/hicolor/128x128/apps")
        .join(format!("{APP_ID}.png"));
    let disk_bytes = fs::read(&icon_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", icon_path.display()));

    assert_eq!(
        APP_ICON_PNG,
        disk_bytes,
        "APP_ICON_PNG must match {}",
        icon_path.display()
    );
    window_icon().expect("embedded 128x128 PNG window icon must decode");
}

#[test]
fn readme_manual_install_matches_hicolor_png_only_contract() {
    let readme_path = repo_root().join("README.md");
    let readme = fs::read_to_string(&readme_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", readme_path.display()));

    for required in [
        "for size in 32 48 64 128 256 512; do",
        &format!("icons/hicolor/${{size}}x${{size}}/apps/{APP_ID}.png"),
        "gtk-update-icon-cache",
    ] {
        assert!(
            readme.contains(required),
            "{} missing `{required}`",
            readme_path.display()
        );
    }
    assert!(
        !readme.contains("scalable/") && !readme.contains(".svg"),
        "{} must not reference legacy scalable SVG icons",
        readme_path.display()
    );
}

#[test]
fn arch_aur_packaging_files_match_install_and_udev_contracts() {
    let root = repo_root();
    let src_dir = root.join("packaging/arch/openhailstorm");
    let bin_dir = root.join("packaging/arch/openhailstorm-bin");

    let src_install =
        fs::read_to_string(src_dir.join("openhailstorm.install")).expect("read source .install");
    let bin_install =
        fs::read_to_string(bin_dir.join("openhailstorm.install")).expect("read bin .install");

    assert_eq!(
        src_install, bin_install,
        "openhailstorm.install must stay identical across source and bin AUR packages"
    );
    for required in [
        "if [ -d /run/udev ]",
        "udevadm control --reload-rules",
        "udevadm trigger --subsystem-match=hidraw",
    ] {
        assert!(
            src_install.contains(required),
            "openhailstorm.install missing `{required}`"
        );
    }

    let expected_pkgver = format!("pkgver={APP_VERSION}");
    let expected_udev_dest = format!("/usr/lib/udev/rules.d/{UDEV_RULE_FILENAME}");
    let expected_desktop = format!("{APP_ID}.desktop");
    for pkgbuild_path in [src_dir.join("PKGBUILD"), bin_dir.join("PKGBUILD")] {
        let pkgbuild = fs::read_to_string(&pkgbuild_path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", pkgbuild_path.display()));
        assert!(
            pkgbuild.lines().any(|line| line == expected_pkgver),
            "{} must match workspace version (`{expected_pkgver}`)",
            pkgbuild_path.display()
        );
        for required in [
            expected_udev_dest.as_str(),
            expected_desktop.as_str(),
            "hicolor",
            "LICENSE",
            "THIRD_PARTY_LICENSES.md",
            "install=openhailstorm.install",
        ] {
            assert!(
                pkgbuild.contains(required),
                "{} missing `{required}`",
                pkgbuild_path.display()
            );
        }
        assert!(
            !pkgbuild.contains("scalable/") && !pkgbuild.contains(".svg"),
            "{} must not reference legacy scalable SVG icons",
            pkgbuild_path.display()
        );
    }
}

#[test]
fn third_party_licenses_documents_fonts_and_permissive_crates() {
    let licenses_path = repo_root().join("THIRD_PARTY_LICENSES.md");
    let content = fs::read_to_string(&licenses_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", licenses_path.display()));

    for required in [
        "SIL OPEN FONT LICENSE Version 1.1",
        "Inter",
        "Spline Sans Mono",
        "Third-Party Rust Crates",
        "bytemuck",
        "hidapi",
        "iced",
        "image",
        "libc",
        "rfd",
        "serde",
        "serde_json",
        "thiserror",
        "tokio",
        "uuid",
    ] {
        assert!(
            content.contains(required),
            "THIRD_PARTY_LICENSES.md missing `{required}`"
        );
    }
}
