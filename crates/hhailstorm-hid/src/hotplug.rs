//! Linux USB `hidraw` hotplug seam (`HotplugWatcher`).
//!
//! Production order:
//! 1. `NetlinkUeventWatcher`: raw `PF_NETLINK` / `NETLINK_KOBJECT_UEVENT` socket subscribing to
//!    both kernel (`1`) and udev (`2`) multicast groups and filtering `SUBSYSTEM=hidraw`
//!    `add`/`remove` events with zero extra C dependencies. Subscribing to udev group `2` ensures
//!    replug events fire *after* `systemd-udevd` applies `69-husky-hailstorm.rules` `uaccess` ACLs.
//! 2. `SysfsPollWatcher`: automatic fallback polling `/sys/class/hidraw` if netlink is
//!    unavailable or fails at runtime.

use std::collections::{BTreeSet, VecDeque};
use std::fs;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Subscribe to both kernel (`1 << 0`) and udev (`1 << 1`) uevent multicast groups.
const NETLINK_UEVENT_GROUPS: u32 = (1 << 0) | (1 << 1);
const LIBUDEV_MAGIC: &[u8; 8] = b"libudev\0";
const LIBUDEV_MIN_HEADER_LEN: usize = 24;
const NETLINK_BUF_LEN: usize = 8192;
const DEFAULT_SYSFS_HIDRAW_DIR: &str = "/sys/class/hidraw";
const DEFAULT_SYSFS_POLL_INTERVAL: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotplugEvent {
    Added { devnode: Option<String> },
    Removed { devnode: Option<String> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HotplugClosed;

/// System-boundary seam for Linux USB `hidraw` hotplug notifications.
pub trait HotplugWatcher: Send + 'static {
    /// Waits up to `timeout` for the next `hidraw` hotplug event.
    ///
    /// Returns `Ok(Some(event))` when an event arrived, `Ok(None)` on timeout, or
    /// `Err(HotplugClosed)` when the underlying source closed permanently.
    fn next_event(&mut self, timeout: Duration) -> Result<Option<HotplugEvent>, HotplugClosed>;
}

/// Parses a Linux `NETLINK_KOBJECT_UEVENT` packet (either raw kernel group-1 NUL-delimited
/// fields or a `libudev\0`-prefixed group-2 packet emitted after udev rules have run).
///
/// Filters strictly to `SUBSYSTEM=hidraw` with `ACTION=add` or `ACTION=remove`.
pub fn parse_kobject_uevent(payload: &[u8]) -> Option<HotplugEvent> {
    let fields = extract_uevent_properties(payload)?;

    let mut action: Option<&str> = None;
    let mut subsystem: Option<&str> = None;
    let mut devname: Option<&str> = None;

    for part in fields.split(|&b| b == 0) {
        if part.is_empty() {
            continue;
        }
        let Ok(entry) = std::str::from_utf8(part) else {
            continue;
        };
        if let Some(val) = entry.strip_prefix("ACTION=") {
            action = Some(val);
        } else if let Some(val) = entry.strip_prefix("SUBSYSTEM=") {
            subsystem = Some(val);
        } else if let Some(val) = entry.strip_prefix("DEVNAME=") {
            devname = Some(val);
        }
    }

    if subsystem != Some("hidraw") {
        return None;
    }

    let devnode = devname.filter(|d| !d.is_empty()).map(|d| {
        if d.starts_with('/') {
            d.to_string()
        } else {
            format!("/dev/{d}")
        }
    });

    match action {
        Some("add") => Some(HotplugEvent::Added { devnode }),
        Some("remove") => Some(HotplugEvent::Removed { devnode }),
        _ => None,
    }
}

fn extract_uevent_properties(payload: &[u8]) -> Option<&[u8]> {
    if payload.starts_with(LIBUDEV_MAGIC) {
        if payload.len() < LIBUDEV_MIN_HEADER_LEN {
            return None;
        }
        let props_off = u32::from_ne_bytes(payload[16..20].try_into().ok()?) as usize;
        let props_len = u32::from_ne_bytes(payload[20..24].try_into().ok()?) as usize;
        let end = props_off.checked_add(props_len)?.min(payload.len());
        if props_off > payload.len() {
            return None;
        }
        Some(&payload[props_off..end])
    } else {
        Some(payload)
    }
}

/// Production Linux `PF_NETLINK` / `NETLINK_KOBJECT_UEVENT` watcher.
pub struct NetlinkUeventWatcher {
    fd: OwnedFd,
}

impl NetlinkUeventWatcher {
    pub fn new() -> io::Result<Self> {
        let fd = open_netlink_uevent_socket()?;
        Ok(Self { fd })
    }
}

impl HotplugWatcher for NetlinkUeventWatcher {
    fn next_event(&mut self, timeout: Duration) -> Result<Option<HotplugEvent>, HotplugClosed> {
        let deadline = Instant::now() + timeout;
        let mut buf = [0u8; NETLINK_BUF_LEN];

        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            let timeout_ms = remaining.as_millis().min(i32::MAX as u128) as i32;

            match poll_readable(&self.fd, timeout_ms) {
                Ok(false) => return Ok(None),
                Ok(true) => match recv_packet(&self.fd, &mut buf) {
                    Ok(0) => return Err(HotplugClosed),
                    Ok(n) => {
                        if let Some(event) = parse_kobject_uevent(&buf[..n]) {
                            return Ok(Some(event));
                        }
                        if Instant::now() >= deadline {
                            return Ok(None);
                        }
                    }
                    Err(err) if is_recoverable_netlink_err(&err) => {
                        if Instant::now() >= deadline {
                            return Ok(None);
                        }
                    }
                    Err(_) => return Err(HotplugClosed),
                },
                Err(err) if err.kind() == io::ErrorKind::Interrupted => {
                    if Instant::now() >= deadline {
                        return Ok(None);
                    }
                }
                Err(_) => return Err(HotplugClosed),
            }
        }
    }
}

fn is_recoverable_netlink_err(err: &io::Error) -> bool {
    matches!(
        err.kind(),
        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
    ) || err.raw_os_error() == Some(libc::ENOBUFS)
}

/// Fallback hotplug watcher polling `/sys/class/hidraw` when netlink is unavailable.
pub struct SysfsPollWatcher {
    sysfs_root: PathBuf,
    poll_interval: Duration,
    next_scan: Instant,
    known_nodes: BTreeSet<String>,
    pending: VecDeque<HotplugEvent>,
}

impl SysfsPollWatcher {
    pub fn new() -> Self {
        Self::with_root(
            PathBuf::from(DEFAULT_SYSFS_HIDRAW_DIR),
            DEFAULT_SYSFS_POLL_INTERVAL,
        )
    }

    pub fn with_root(sysfs_root: PathBuf, poll_interval: Duration) -> Self {
        let known_nodes = scan_hidraw_nodes(&sysfs_root);
        let interval = poll_interval.max(Duration::from_millis(1));
        Self {
            sysfs_root,
            poll_interval: interval,
            next_scan: Instant::now(),
            known_nodes,
            pending: VecDeque::new(),
        }
    }

    fn refresh(&mut self) {
        let current = scan_hidraw_nodes(&self.sysfs_root);
        for added in current.difference(&self.known_nodes) {
            self.pending.push_back(HotplugEvent::Added {
                devnode: Some(format!("/dev/{added}")),
            });
        }
        for removed in self.known_nodes.difference(&current) {
            self.pending.push_back(HotplugEvent::Removed {
                devnode: Some(format!("/dev/{removed}")),
            });
        }
        self.known_nodes = current;
        self.next_scan = Instant::now() + self.poll_interval;
    }
}

impl Default for SysfsPollWatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl HotplugWatcher for SysfsPollWatcher {
    fn next_event(&mut self, timeout: Duration) -> Result<Option<HotplugEvent>, HotplugClosed> {
        if let Some(ev) = self.pending.pop_front() {
            return Ok(Some(ev));
        }

        let deadline = Instant::now() + timeout;
        loop {
            let now = Instant::now();
            if now >= self.next_scan {
                self.refresh();
                if let Some(ev) = self.pending.pop_front() {
                    return Ok(Some(ev));
                }
            }

            let now = Instant::now();
            if now >= deadline {
                return Ok(None);
            }
            let wait_until = deadline.min(self.next_scan);
            let sleep_dur = wait_until.saturating_duration_since(now);
            if !sleep_dur.is_zero() {
                std::thread::sleep(sleep_dur);
            }
        }
    }
}

/// Production Linux hotplug watcher: `NetlinkUeventWatcher` with automatic
/// `SysfsPollWatcher` fallback at startup or on fatal netlink errors.
pub enum LinuxHotplugWatcher {
    Netlink(NetlinkUeventWatcher),
    SysfsPoll(SysfsPollWatcher),
}

impl LinuxHotplugWatcher {
    pub fn new() -> Self {
        match NetlinkUeventWatcher::new() {
            Ok(netlink) => Self::Netlink(netlink),
            Err(_) => Self::SysfsPoll(SysfsPollWatcher::new()),
        }
    }
}

impl Default for LinuxHotplugWatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl HotplugWatcher for LinuxHotplugWatcher {
    fn next_event(&mut self, timeout: Duration) -> Result<Option<HotplugEvent>, HotplugClosed> {
        match self {
            Self::Netlink(w) => match w.next_event(timeout) {
                Ok(ev) => Ok(ev),
                Err(HotplugClosed) => {
                    *self = Self::SysfsPoll(SysfsPollWatcher::new());
                    Ok(None)
                }
            },
            Self::SysfsPoll(w) => w.next_event(timeout),
        }
    }
}

fn scan_hidraw_nodes(root: &Path) -> BTreeSet<String> {
    let Ok(entries) = fs::read_dir(root) else {
        return BTreeSet::new();
    };
    entries
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| name.starts_with("hidraw"))
        .collect()
}

#[allow(unsafe_code)]
fn open_netlink_uevent_socket() -> io::Result<OwnedFd> {
    // SAFETY: `libc::socket` with standard Linux netlink constants has no pointer arguments.
    let raw_fd = unsafe {
        libc::socket(
            libc::PF_NETLINK,
            libc::SOCK_DGRAM | libc::SOCK_CLOEXEC | libc::SOCK_NONBLOCK,
            libc::NETLINK_KOBJECT_UEVENT,
        )
    };
    if raw_fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `raw_fd` is a newly created valid file descriptor owned exclusively by us.
    let fd = unsafe { OwnedFd::from_raw_fd(raw_fd) };

    // SAFETY: `sockaddr_nl` is a POD C struct safe to zero-initialize.
    let mut addr: libc::sockaddr_nl = unsafe { std::mem::zeroed() };
    addr.nl_family = libc::AF_NETLINK as libc::sa_family_t;
    addr.nl_pid = 0;
    addr.nl_groups = NETLINK_UEVENT_GROUPS;

    // SAFETY: `fd` is valid and `addr` is properly initialized for `size_of::<sockaddr_nl>()`.
    let rc = unsafe {
        libc::bind(
            fd.as_raw_fd(),
            (&raw const addr).cast::<libc::sockaddr>(),
            std::mem::size_of::<libc::sockaddr_nl>() as libc::socklen_t,
        )
    };
    if rc < 0 {
        return Err(io::Error::last_os_error());
    }

    Ok(fd)
}

#[allow(unsafe_code)]
fn poll_readable(fd: &OwnedFd, timeout_ms: i32) -> io::Result<bool> {
    let mut pfd = libc::pollfd {
        fd: fd.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: `pfd` points to a single valid `pollfd` struct with a valid open fd.
    let rc = unsafe { libc::poll(&raw mut pfd, 1, timeout_ms) };
    if rc < 0 {
        Err(io::Error::last_os_error())
    } else if rc == 0 {
        Ok(false)
    } else if (pfd.revents & (libc::POLLHUP | libc::POLLNVAL)) != 0 {
        Err(io::Error::new(
            io::ErrorKind::BrokenPipe,
            "netlink socket closed",
        ))
    } else {
        // Return true on POLLIN or POLLERR so recv_packet can inspect/drain transient ENOBUFS.
        Ok((pfd.revents & (libc::POLLIN | libc::POLLERR)) != 0)
    }
}

#[allow(unsafe_code)]
fn recv_packet(fd: &OwnedFd, buf: &mut [u8]) -> io::Result<usize> {
    // SAFETY: `fd` is valid and `buf` is a writable slice of `buf.len()` bytes.
    let n = unsafe { libc::recv(fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len(), 0) };
    if n < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(n as usize)
    }
}
