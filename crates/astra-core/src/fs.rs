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
    // `name.ext.tmp`, not `name.tmp`: parallel writes of `x.dll` and `x.exe` must not collide.
    let mut tmp_name = path.file_name().unwrap_or_default().to_owned();
    tmp_name.push(".tmp");
    let tmp = path.with_file_name(tmp_name);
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
        assert!(!dir.join("sub").join("a.toml.tmp").exists());
    }

    #[test]
    fn same_stem_different_extension_do_not_share_a_temp_file() {
        let dir = crate::tests::temp_dir("write_atomic_stems");
        // One writer per file, like parallel downloads (each path is written once at a time).
        std::thread::scope(|s| {
            let dir = &dir;
            s.spawn(move || {
                for _ in 0..50 {
                    write_atomic(&dir.join("jimage.dll"), &[1; 4096]).unwrap();
                }
            });
            s.spawn(move || {
                for _ in 0..50 {
                    write_atomic(&dir.join("jimage.exe"), &[2; 100]).unwrap();
                }
            });
        });
        assert_eq!(
            std::fs::read(dir.join("jimage.dll")).unwrap(),
            vec![1; 4096]
        );
        assert_eq!(std::fs::read(dir.join("jimage.exe")).unwrap(), vec![2; 100]);
    }

    #[test]
    fn stale_tmp_from_crash_does_not_break_next_write() {
        let dir = crate::tests::temp_dir("write_atomic_stale");
        let path = dir.join("a.toml");
        std::fs::write(dir.join("a.toml.tmp"), b"half-writt").unwrap();
        write_atomic(&path, b"ok").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"ok");
    }
}
