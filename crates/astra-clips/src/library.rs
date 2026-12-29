//! Saved clips on disk: `<folder>/<year>/<month>/AstraClip_2026-12-11_21-42-15.mp4`, with a
//! small sidecar per clip in `<folder>/.astra/` (metadata JSON and a thumbnail taken while
//! recording – the gallery never has to decode a video).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// What the gallery shows about a clip besides the file itself.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClipMeta {
    pub duration_ms: u64,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub audio: bool,
    pub instance: String,
    pub minecraft: String,
    pub loader: String,
    /// When it was saved, local time, e.g. `11.12.2026 · 21:42`.
    pub saved: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    pub path: PathBuf,
    /// File name without `.mp4`.
    pub name: String,
    /// Last change of the file, Unix seconds (= when it was saved, unless edited).
    pub modified: u64,
    pub size: u64,
    pub meta: Option<ClipMeta>,
    /// Thumbnail PNG, if one was saved with the clip.
    pub thumb: Option<PathBuf>,
}

/// `%USERPROFILE%\Videos\Astra Client\Clips`.
pub fn default_folder() -> PathBuf {
    let home = std::env::var_os("USERPROFILE").map_or_else(|| PathBuf::from("."), PathBuf::from);
    home.join("Videos").join("Astra Client").join("Clips")
}

fn sidecar_dir(root: &Path) -> PathBuf {
    root.join(".astra")
}

/// Sidecar files are keyed by the clip's path below the root, so equal names in different
/// months do not collide.
fn sidecar(root: &Path, clip: &Path, ext: &str) -> PathBuf {
    let rel = clip.strip_prefix(root).unwrap_or(clip);
    let key: String = rel
        .with_extension("")
        .to_string_lossy()
        .chars()
        .map(|c| if c == '\\' || c == '/' { '_' } else { c })
        .collect();
    sidecar_dir(root).join(format!("{key}.{ext}"))
}

/// Path for a new clip saved at local time `t` (year, month, day, hour, minute, second).
pub fn new_clip_path(root: &Path, t: [u16; 6]) -> PathBuf {
    let [y, mo, d, h, mi, s] = t;
    let dir = root.join(format!("{y:04}")).join(format!("{mo:02}"));
    let base = format!("AstraClip_{y:04}-{mo:02}-{d:02}_{h:02}-{mi:02}-{s:02}");
    let mut path = dir.join(format!("{base}.mp4"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{base}_{n}.mp4"));
        n += 1;
    }
    path
}

/// Stores metadata and thumbnail (RGB) next to a freshly saved clip.
pub fn write_sidecars(
    root: &Path,
    clip: &Path,
    meta: &ClipMeta,
    thumb: Option<(u32, u32, &[u8])>,
) -> std::io::Result<()> {
    std::fs::create_dir_all(sidecar_dir(root))?;
    hide(&sidecar_dir(root));
    std::fs::write(
        sidecar(root, clip, "json"),
        serde_json::to_vec_pretty(meta)?,
    )?;
    if let Some((w, h, rgb)) = thumb {
        let file = std::fs::File::create(sidecar(root, clip, "png"))?;
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header()
            .and_then(|mut w| w.write_image_data(rgb))
            .map_err(std::io::Error::other)?;
    }
    Ok(())
}

#[cfg(windows)]
fn hide(path: &Path) {
    use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, SetFileAttributesW};
    let wide = windows::core::HSTRING::from(path.as_os_str());
    // SAFETY: valid null-terminated path; failure only means the folder stays visible.
    unsafe {
        let _ = SetFileAttributesW(&wide, FILE_ATTRIBUTE_HIDDEN);
    }
}

#[cfg(not(windows))]
fn hide(_: &Path) {}

/// All clips under `root` (year/month folders and the root itself), newest first.
/// Reads only directory entries and the small sidecars.
pub fn scan(root: &Path) -> Vec<Clip> {
    let mut out = Vec::new();
    let mut dirs = vec![(root.to_path_buf(), 0)];
    while let Some((dir, depth)) = dirs.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in entries.flatten() {
            let path = e.path();
            let Ok(md) = e.metadata() else { continue };
            if md.is_dir() {
                if depth < 2 && e.file_name() != ".astra" {
                    dirs.push((path, depth + 1));
                }
                continue;
            }
            if !path
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("mp4"))
            {
                continue; // also skips unfinished `.mp4.part`
            }
            let meta = std::fs::read(sidecar(root, &path, "json"))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok());
            let thumb = Some(sidecar(root, &path, "png")).filter(|p| p.is_file());
            out.push(Clip {
                name: path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                modified: md
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_secs()),
                size: md.len(),
                meta,
                thumb,
                path,
            });
        }
    }
    out.sort_by(|a, b| {
        b.modified
            .cmp(&a.modified)
            .then_with(|| b.name.cmp(&a.name))
    });
    out
}

/// A file name the player typed, made safe; `None` if nothing usable is left.
pub fn clean_name(name: &str) -> Option<String> {
    let s: String = name
        .trim()
        .chars()
        .filter(|c| {
            !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') && !c.is_control()
        })
        .collect();
    let s = s.trim().trim_end_matches('.').trim().to_string();
    let s = s.strip_suffix(".mp4").unwrap_or(&s).to_string();
    (!s.is_empty() && s.chars().count() <= 100).then_some(s)
}

/// Renames a clip (and its sidecars). Refuses to overwrite another file.
pub fn rename(root: &Path, clip: &Path, new_name: &str) -> std::io::Result<PathBuf> {
    let name = clean_name(new_name)
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "Ungültiger Name"))?;
    let target = clip.with_file_name(format!("{name}.mp4"));
    if target == clip {
        return Ok(target);
    }
    if target.exists() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "Name schon vergeben",
        ));
    }
    std::fs::rename(clip, &target)?;
    for ext in ["json", "png"] {
        let _ = std::fs::rename(sidecar(root, clip, ext), sidecar(root, &target, ext));
    }
    Ok(target)
}

/// Moves a clip to the recycle bin (the player can restore it) and removes its sidecars.
pub fn delete(root: &Path, clip: &Path) -> std::io::Result<()> {
    recycle(clip)?;
    for ext in ["json", "png"] {
        let _ = std::fs::remove_file(sidecar(root, clip, ext));
    }
    Ok(())
}

#[cfg(windows)]
fn recycle(path: &Path) -> std::io::Result<()> {
    use windows::Win32::UI::Shell::{
        FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, SHFILEOPSTRUCTW,
        SHFileOperationW,
    };
    let mut from: Vec<u16> = path.as_os_str().encode_wide_lossy();
    from.extend([0, 0]); // double null-terminated list
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: windows::core::PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI).0 as u16,
        ..Default::default()
    };
    // SAFETY: `from` outlives the call and is double null-terminated.
    let r = unsafe { SHFileOperationW(&mut op) };
    if r != 0 || op.fAnyOperationsAborted.as_bool() || path.exists() {
        return Err(std::io::Error::other(format!("Papierkorb: Fehler {r}")));
    }
    Ok(())
}

#[cfg(not(windows))]
fn recycle(path: &Path) -> std::io::Result<()> {
    std::fs::remove_file(path)
}

trait WideLossy {
    fn encode_wide_lossy(&self) -> Vec<u16>;
}

#[cfg(windows)]
impl WideLossy for std::ffi::OsStr {
    fn encode_wide_lossy(&self) -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        self.encode_wide().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("astra-clips-lib-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn names_are_ordered_by_date_and_never_collide() {
        let root = tmp("names");
        let p = new_clip_path(&root, [2026, 12, 11, 21, 42, 15]);
        assert!(p.ends_with("2026/12/AstraClip_2026-12-11_21-42-15.mp4"));
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, b"x").unwrap();
        assert!(
            new_clip_path(&root, [2026, 12, 11, 21, 42, 15])
                .ends_with("AstraClip_2026-12-11_21-42-15_2.mp4")
        );
    }

    #[test]
    fn scan_rename_and_sidecars() {
        let root = tmp("scan");
        let a = new_clip_path(&root, [2026, 11, 1, 10, 0, 0]);
        let b = new_clip_path(&root, [2026, 12, 1, 10, 0, 0]);
        for p in [&a, &b] {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"video").unwrap();
        }
        std::fs::write(b.with_extension("mp4.part"), b"half").unwrap();
        let meta = ClipMeta {
            duration_ms: 30_000,
            instance: "PvP".into(),
            ..Default::default()
        };
        write_sidecars(&root, &b, &meta, Some((2, 1, &[255, 0, 0, 0, 0, 255]))).unwrap();
        let clips = scan(&root);
        assert_eq!(clips.len(), 2, "unfinished files are not clips");
        let found = clips.iter().find(|c| c.path == b).unwrap();
        assert_eq!(found.meta.as_ref().unwrap().instance, "PvP");
        assert!(found.thumb.is_some());

        let renamed = rename(&root, &b, "  Mein Clutch: 1v3?  ").unwrap();
        assert_eq!(renamed.file_name().unwrap(), "Mein Clutch 1v3.mp4");
        let again = scan(&root);
        let r = again.iter().find(|c| c.path == renamed).unwrap();
        assert!(
            r.meta.is_some() && r.thumb.is_some(),
            "sidecars follow the rename"
        );
        std::fs::write(renamed.with_file_name("Belegt.mp4"), b"y").unwrap();
        assert!(
            rename(&root, &renamed, "Belegt").is_err(),
            "never overwrites another clip"
        );
        assert!(clean_name("  ").is_none() && clean_name("a/b").as_deref() == Some("ab"));
    }

    /// Puts a small test file into the real recycle bin: `cargo test -p astra-clips -- --ignored`.
    #[test]
    #[ignore]
    fn delete_goes_to_the_recycle_bin() {
        let root = tmp("delete");
        let p = new_clip_path(&root, [2026, 1, 1, 0, 0, 0]);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, b"x").unwrap();
        write_sidecars(&root, &p, &ClipMeta::default(), None).unwrap();
        delete(&root, &p).unwrap();
        assert!(!p.exists());
        assert!(scan(&root).is_empty());
    }
}
