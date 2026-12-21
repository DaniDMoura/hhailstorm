use std::path::PathBuf;

use hhailstorm::platform::{LockError, SingleInstanceLock};
use tempfile::TempDir;

#[test]
fn flock_guard_blocks_duplicate_instance_and_releases_on_drop() {
    let dir = TempDir::new().unwrap();
    let lock_path = dir.path().join("hhailstorm.lock");

    let first = SingleInstanceLock::acquire_at(&lock_path).expect("first instance acquires lock");
    assert_eq!(first.path(), lock_path.as_path());

    let second = SingleInstanceLock::acquire_at(&lock_path);
    assert!(
        matches!(second, Err(LockError::AlreadyRunning(ref p)) if p == &lock_path),
        "duplicate launch must fail with AlreadyRunning, got {second:?}"
    );

    drop(first);

    let third = SingleInstanceLock::acquire_at(&lock_path)
        .expect("new instance acquires lock after first exits");
    assert_eq!(third.path(), lock_path.as_path());
}

#[test]
fn default_lock_path_prefers_xdg_runtime_dir_and_falls_back_to_tmp_uid() {
    let xdg = SingleInstanceLock::resolve_lock_path(Some(PathBuf::from("/run/user/1000")), 1000);
    assert_eq!(xdg, PathBuf::from("/run/user/1000/hhailstorm.lock"));

    let fallback = SingleInstanceLock::resolve_lock_path(None, 1000);
    assert_eq!(fallback, PathBuf::from("/tmp/hhailstorm-1000.lock"));

    let empty_xdg = SingleInstanceLock::resolve_lock_path(Some(PathBuf::new()), 42);
    assert_eq!(empty_xdg, PathBuf::from("/tmp/hhailstorm-42.lock"));
}
