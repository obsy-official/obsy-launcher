use crate::error::ApiError;
use std::path::{Path, PathBuf};
use sysinfo::Disks;

fn nearest_existing_path(path: &Path) -> PathBuf {
    let mut current = path.to_path_buf();
    while !current.exists() {
        if !current.pop() {
            return PathBuf::from("/");
        }
    }
    current.canonicalize().unwrap_or(current)
}

pub fn available_bytes_for_path(path: &Path) -> Option<u64> {
    let target = nearest_existing_path(path);
    let disks = Disks::new_with_refreshed_list();
    let mut best_match: Option<(usize, u64)> = None;

    for disk in disks.list() {
        let mount = disk.mount_point();
        if target.starts_with(mount) {
            let len = mount.as_os_str().len();
            if best_match.is_none_or(|(best_len, _)| len > best_len) {
                best_match = Some((len, disk.available_space()));
            }
        }
    }

    best_match.map(|(_, bytes)| bytes)
}

pub fn ensure_disk_space(path: &Path, required_bytes: u64) -> Result<(), ApiError> {
    if required_bytes == 0 {
        return Ok(());
    }
    if let Some(available) = available_bytes_for_path(path) {
        if available < required_bytes {
            let required_mb = required_bytes.div_ceil(1024 * 1024);
            let available_mb = available / (1024 * 1024);
            return Err(ApiError::disk_space(required_mb, available_mb));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;

    #[test]
    fn ensure_disk_space_allows_small_and_rejects_huge() {
        let dir = std::env::temp_dir();
        assert!(ensure_disk_space(&dir, 1).is_ok());

        let err = ensure_disk_space(&dir, u64::MAX).unwrap_err();
        assert_eq!(err.code, ErrorCode::DiskSpace);
        assert!(err.required_mb.is_some());
        assert!(err.available_mb.is_some());
    }
}
