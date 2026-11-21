use std::io::{self, Write};
use std::path::Path;

/// Writes `bytes` so that `path` holds either the old or the new content, never a half-written file.
///
/// Writes a sibling `.tmp`, flushes it to disk, then renames over the target
/// (`MoveFileExW` with `REPLACE_EXISTING` on Windows, which is atomic on the same volume).
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_existing_file_and_leaves_no_tmp() {
        let dir = crate::tests::temp_dir("write_atomic");
        let path = dir.join("sub").join("a.toml");
        write_atomic(&path, b"one").unwrap();
        write_atomic(&path, b"two").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        assert!(!path.with_extension("tmp").exists());
    }

    #[test]
    fn stale_tmp_from_crash_does_not_break_next_write() {
        let dir = crate::tests::temp_dir("write_atomic_stale");
        let path = dir.join("a.toml");
        std::fs::write(path.with_extension("tmp"), b"half-writt").unwrap();
        write_atomic(&path, b"ok").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"ok");
    }
}
