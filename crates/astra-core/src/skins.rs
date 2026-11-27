//! The skin library (Skins page): skins the player added, kept on disk next to a small index.
//!
//! Every skin is validated with `skin::decode` and stored re-encoded as a clean 64×64 PNG, so
//! the library never holds anything but a valid skin (no metadata, legacy skins converted).
//! The file name is the SHA-1 of that PNG, so adding the same skin twice keeps one copy.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::skin::{self, Skin};

const INDEX: &str = "library.json";
const MAX_NAME: usize = 40;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// SHA-1 of the stored PNG (hex), also its file name.
    pub id: String,
    pub name: String,
    pub slim: bool,
    /// Unix seconds.
    pub added: u64,
}

pub fn dir(root: &Path) -> PathBuf {
    root.join("skins")
}

fn file(root: &Path, id: &str) -> Option<PathBuf> {
    // Ids are hex hashes; anything else never becomes a path.
    (id.len() == 40 && id.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| dir(root).join(format!("{id}.png")))
}

/// The library, newest first. A missing or broken index is an empty library.
pub fn list(root: &Path) -> Vec<Entry> {
    let mut entries: Vec<Entry> = std::fs::read(dir(root).join(INDEX))
        .ok()
        // Tolerates a BOM from editors that add one.
        .and_then(|b| {
            serde_json::from_slice(b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&b)).ok()
        })
        .unwrap_or_default();
    entries.retain(|e| file(root, &e.id).is_some_and(|f| f.is_file()));
    entries.sort_by_key(|e| std::cmp::Reverse(e.added));
    entries
}

fn save_index(root: &Path, entries: &[Entry]) -> std::io::Result<()> {
    let json = serde_json::to_vec_pretty(entries).map_err(std::io::Error::other)?;
    crate::fs::write_atomic(&dir(root).join(INDEX), &json)
}

/// The stored PNG and its decoded pixels.
pub fn load(root: &Path, entry: &Entry) -> Result<(Vec<u8>, Skin), String> {
    let path = file(root, &entry.id).ok_or("Ungültiger Skin.")?;
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    let skin = skin::decode(&bytes, entry.slim)?;
    Ok((bytes, skin))
}

/// Adds a skin from PNG bytes (a file the user picked). `slim: None` guesses the arm model.
/// Returns the entry; an identical skin already in the library is returned unchanged.
pub fn add(root: &Path, png: &[u8], name: &str, slim: Option<bool>) -> Result<Entry, String> {
    let decoded = skin::decode(png, false).map_err(|e| {
        tracing::info!("rejected skin file: {e}");
        "Das ist kein gültiger Minecraft-Skin (PNG mit 64 × 64 oder 64 × 32 Pixeln).".to_string()
    })?;
    let slim = slim.unwrap_or_else(|| looks_slim(&decoded.rgba));
    add_rgba(root, &decoded.rgba, name, slim)
}

/// Adds decoded pixels (e.g. the skin currently on the account).
pub fn add_rgba(root: &Path, rgba: &[u8], name: &str, slim: bool) -> Result<Entry, String> {
    let png = encode(rgba)?;
    let id = crate::minecraft::sha1_hex(&png);
    let mut entries = list(root);
    if let Some(e) = entries.iter().find(|e| e.id == id) {
        return Ok(e.clone());
    }
    let path = file(root, &id).ok_or("Ungültiger Skin.")?;
    crate::fs::write_atomic(&path, &png).map_err(|e| e.to_string())?;
    let entry = Entry {
        id,
        name: clean_name(name),
        slim,
        added: crate::instance::now(),
    };
    entries.push(entry.clone());
    save_index(root, &entries).map_err(|e| e.to_string())?;
    Ok(entry)
}

/// Changes name or arm model of a library skin.
pub fn update(root: &Path, entry: &Entry) -> Result<(), String> {
    let mut entries = list(root);
    let e = entries
        .iter_mut()
        .find(|e| e.id == entry.id)
        .ok_or("Skin nicht gefunden.")?;
    e.name = clean_name(&entry.name);
    e.slim = entry.slim;
    save_index(root, &entries).map_err(|e| e.to_string())
}

pub fn remove(root: &Path, id: &str) -> Result<(), String> {
    let mut entries = list(root);
    entries.retain(|e| e.id != id);
    save_index(root, &entries).map_err(|e| e.to_string())?;
    if let Some(path) = file(root, id) {
        let _ = std::fs::remove_file(path);
    }
    Ok(())
}

/// Two skins look the same in game: fully transparent pixels count as equal whatever their
/// colour (Mojang may store them differently).
pub fn same_pixels(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len()
        && a.as_chunks::<4>()
            .0
            .iter()
            .zip(b.as_chunks::<4>().0)
            .all(|(p, q)| (p[3] == 0 && q[3] == 0) || p == q)
}

/// Slim ("Alex") skins leave the 4th arm column empty: the same check the game's skin tools use.
pub fn looks_slim(rgba: &[u8]) -> bool {
    // (x, y, w, h): the extra column of both arms, base and outer layer.
    const AREAS: [(usize, usize, usize, usize); 4] = [
        (50, 16, 2, 4),
        (54, 20, 2, 12),
        (42, 48, 2, 4),
        (46, 52, 2, 12),
    ];
    AREAS.iter().all(|&(x, y, w, h)| {
        (y..y + h).all(|py| (x..x + w).all(|px| rgba.get((py * 64 + px) * 4 + 3) == Some(&0)))
    })
}

fn clean_name(name: &str) -> String {
    let name: String = name
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_NAME)
        .collect();
    let name = name.trim();
    if name.is_empty() {
        "Skin".into()
    } else {
        name.into()
    }
}

fn encode(rgba: &[u8]) -> Result<Vec<u8>, String> {
    if rgba.len() != 64 * 64 * 4 {
        return Err("Ungültiger Skin.".into());
    }
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, 64, 64);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    w.write_image_data(rgba).map_err(|e| e.to_string())?;
    drop(w);
    Ok(out)
}

/// Flat front view (16×32, RGBA) for thumbnails: head, body, arms and legs with their outer
/// layer on top, like the figure in the game's skin menu.
pub fn front_view(rgba: &[u8], slim: bool) -> Vec<u8> {
    let arm = if slim { 3 } else { 4 };
    // (source x, y of the front face; destination x, y; width, height)
    let mut parts: Vec<(usize, usize, usize, usize, usize, usize)> = vec![
        (8, 8, 4, 0, 8, 8),            // head
        (20, 20, 4, 8, 8, 12),         // body
        (4, 20, 4, 20, 4, 12),         // right leg
        (20, 52, 8, 20, 4, 12),        // left leg
        (44, 20, 4 - arm, 8, arm, 12), // right arm (viewer's left)
        (36, 52, 12, 8, arm, 12),      // left arm
    ];
    // Outer layers at the same places.
    parts.extend([
        (40, 8, 4, 0, 8, 8),
        (20, 36, 4, 8, 8, 12),
        (4, 36, 4, 20, 4, 12),
        (4, 52, 8, 20, 4, 12),
        (44, 36, 4 - arm, 8, arm, 12),
        (52, 52, 12, 8, arm, 12),
    ]);
    let mut out = vec![0u8; 16 * 32 * 4];
    for (i, &(sx, sy, dx, dy, w, h)) in parts.iter().enumerate() {
        let outer = i >= 6;
        for y in 0..h {
            for x in 0..w {
                let s = ((sy + y) * 64 + sx + x) * 4;
                let d = ((dy + y) * 16 + dx + x) * 4;
                let Some(px) = rgba.get(s..s + 4) else {
                    continue;
                };
                // Base layer is opaque in game; outer layer only where it has pixels.
                if !outer {
                    out[d..d + 4].copy_from_slice(&[px[0], px[1], px[2], 255]);
                } else if px[3] > 0 {
                    out[d..d + 4].copy_from_slice(px);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(name: &str) -> PathBuf {
        let r = std::env::temp_dir().join(format!("astra-skins-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        r
    }

    fn skin_png(fill: u8, slim_gap: bool) -> Vec<u8> {
        let mut rgba = vec![fill; 64 * 64 * 4];
        if slim_gap {
            for &(x, y, w, h) in &[
                (50, 16, 2, 4),
                (54, 20, 2, 12),
                (42, 48, 2, 4),
                (46, 52, 2, 12),
            ] {
                for py in y..y + h {
                    for px in x..x + w {
                        rgba[(py * 64 + px) * 4 + 3] = 0;
                    }
                }
            }
        }
        encode(&rgba).unwrap()
    }

    #[test]
    fn library_adds_dedupes_updates_and_removes() {
        let r = root("lib");
        let a = add(&r, &skin_png(200, false), "Mein Skin", None).unwrap();
        assert!(!a.slim);
        // Same pixels again: no second copy.
        let again = add(&r, &skin_png(200, false), "Anderer Name", None).unwrap();
        assert_eq!(again.id, a.id);
        let b = add(&r, &skin_png(100, true), "  Alex\n", None).unwrap();
        assert!(b.slim, "empty 4th arm column means slim");
        assert_eq!(b.name, "Alex");
        assert_eq!(list(&r).len(), 2);

        let mut renamed = a.clone();
        renamed.slim = true;
        update(&r, &renamed).unwrap();
        assert!(list(&r).iter().find(|e| e.id == a.id).unwrap().slim);

        let (_, decoded) = load(&r, &b).unwrap();
        assert_eq!(decoded.rgba.len(), 64 * 64 * 4);

        remove(&r, &a.id).unwrap();
        assert_eq!(list(&r).len(), 1);
        assert!(!file(&r, &a.id).unwrap().exists());
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn rejects_non_skins_and_unsafe_ids() {
        let r = root("bad");
        assert!(add(&r, b"<html>", "x", None).is_err());
        assert!(file(&r, "../../evil").is_none());
        assert!(remove(&r, "../x").is_ok(), "unknown ids are ignored");
    }

    #[test]
    fn transparent_pixels_compare_equal_and_front_view_has_its_size() {
        let a = [0, 0, 0, 0, 1, 2, 3, 255];
        let b = [9, 9, 9, 0, 1, 2, 3, 255];
        assert!(same_pixels(&a, &b));
        assert!(!same_pixels(&a, &[0, 0, 0, 0, 1, 2, 4, 255]));
        let rgba = vec![255u8; 64 * 64 * 4];
        assert_eq!(front_view(&rgba, false).len(), 16 * 32 * 4);
        assert_eq!(front_view(&rgba, true).len(), 16 * 32 * 4);
    }
}
