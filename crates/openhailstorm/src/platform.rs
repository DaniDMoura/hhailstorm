//! Linux single-instance per-user `flock` guard (ADR-0004).
//!
//! Lock file location: `$XDG_RUNTIME_DIR/openhailstorm.lock`, falling back to
//! `/tmp/openhailstorm-<uid>.lock`.

use std::fs::{File, OpenOptions};
use std::io::{self, ErrorKind};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub enum LockError {
    AlreadyRunning(PathBuf),
    Io { path: PathBuf, source: io::Error },
}

impl std::fmt::Display for LockError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AlreadyRunning(path) => write!(
                f,
                "openhailstorm is already running (lock held at {})",
                path.display()
            ),
            Self::Io { path, source } => {
                write!(f, "failed to acquire lock at {}: {source}", path.display())
            }
        }
    }
}

impl std::error::Error for LockError {}

/// Holds an exclusive non-blocking advisory `flock` until dropped.
#[derive(Debug)]
pub struct SingleInstanceLock {
    file: File,
    path: PathBuf,
}

impl SingleInstanceLock {
    pub fn resolve_lock_path(xdg_runtime_dir: Option<PathBuf>, uid: u32) -> PathBuf {
        match xdg_runtime_dir {
            Some(dir) if !dir.as_os_str().is_empty() => dir.join("openhailstorm.lock"),
            _ => PathBuf::from(format!("/tmp/openhailstorm-{uid}.lock")),
        }
    }

    pub fn default_lock_path() -> PathBuf {
        let xdg = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
        let uid = current_uid();
        Self::resolve_lock_path(xdg, uid)
    }

    pub fn acquire_default() -> Result<Self, LockError> {
        Self::acquire_at(&Self::default_lock_path())
    }

    pub fn acquire_at(path: &Path) -> Result<Self, LockError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|source| LockError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        }

        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(path)
            .map_err(|source| LockError::Io {
                path: path.to_path_buf(),
                source,
            })?;

        match try_flock_exclusive(&file) {
            Ok(()) => Ok(Self {
                file,
                path: path.to_path_buf(),
            }),
            Err(err) if err.kind() == ErrorKind::WouldBlock => {
                Err(LockError::AlreadyRunning(path.to_path_buf()))
            }
            Err(source) => Err(LockError::Io {
                path: path.to_path_buf(),
                source,
            }),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for SingleInstanceLock {
    fn drop(&mut self) {
        // Explicit `LOCK_UN` releases the lock immediately even if a concurrent thread is in a
        // `fork()`/`exec()` window before `O_CLOEXEC` closes the inherited descriptor.
        unlock_flock(&self.file);
    }
}

#[allow(unsafe_code)]
fn current_uid() -> u32 {
    // SAFETY: `libc::getuid` is a thread-safe syscall with no preconditions or pointer arguments.
    unsafe { libc::getuid() }
}

#[allow(unsafe_code)]
fn try_flock_exclusive(file: &File) -> io::Result<()> {
    // SAFETY: `file.as_raw_fd()` is a valid open file descriptor owned by `file`.
    let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if rc == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[allow(unsafe_code)]
fn unlock_flock(file: &File) {
    // SAFETY: `file.as_raw_fd()` is a valid open file descriptor owned by `SingleInstanceLock`.
    unsafe {
        let _ = libc::flock(file.as_raw_fd(), libc::LOCK_UN);
    }
}
