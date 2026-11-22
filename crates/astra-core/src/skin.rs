//! Minecraft skin textures: download, cache and validate.
//!
//! A skin is untrusted input (it comes from the network): size, PNG format and dimensions are
//! checked before anything uses it. Old 64×32 skins are converted to the 64×64 layout.

use std::path::Path;

/// Default skin shown when signed out. Mojang's asset, so it is fetched from the official
/// texture server and cached, never bundled with the app.
pub const STEVE_URL: &str = "https://textures.minecraft.net/texture/31f477eb1a7beee631c2ca64d06f8f68fa93a3386d04452ab27f43acdf1b60cb";

const SIZE: usize = 64;
/// Real skins are a few KB; anything far bigger is not a skin.
const MAX_BYTES: usize = 256 * 1024;

/// 64×64 RGBA pixels (row-major) plus the arm model.
#[derive(Clone, PartialEq)]
pub struct Skin {
    pub rgba: Vec<u8>,
    /// 3 px "Alex" arms instead of 4 px "Steve" arms.
    pub slim: bool,
}

impl std::fmt::Debug for Skin {
    // The pixel buffer is 16 KB; keep logs readable.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Skin {{ slim: {}, {} bytes }}",
            self.slim,
            self.rgba.len()
        )
    }
}

/// Validates and decodes a skin PNG (64×64, or legacy 64×32 which gets converted).
pub fn decode(bytes: &[u8], slim: bool) -> Result<Skin, String> {
    if bytes.len() > MAX_BYTES {
        return Err(format!("skin file too large ({} bytes)", bytes.len()));
    }
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| format!("not a PNG: {e}"))?;
    let (w, h) = (reader.info().width as usize, reader.info().height as usize);
    if w != SIZE || !(h == SIZE || h == SIZE / 2) {
        return Err(format!("unexpected skin size {w}×{h}"));
    }
    let mut buf = vec![0; reader.output_buffer_size()];
    let frame = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("broken PNG: {e}"))?;
    let px = &buf[..frame.buffer_size()];
    let rgba: Vec<u8> = match frame.color_type {
        png::ColorType::Rgba => px.to_vec(),
        png::ColorType::Rgb => px
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&[r, g, b]| [r, g, b, 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => px
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[g, a]| [g, g, g, a])
            .collect(),
        png::ColorType::Grayscale => px.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return Err("palette not expanded".into()),
    };
    let rgba = if h == SIZE {
        rgba
    } else {
        legacy_to_modern(&rgba)
    };
    Ok(Skin { rgba, slim })
}

/// A skin from Mojang's texture server: from cache, otherwise downloaded once and cached under
/// its texture hash. A corrupt cache file is ignored and replaced.
pub async fn fetch(url: &str, slim: bool, cache_dir: &Path) -> Result<Skin, String> {
    let hash = texture_hash(url).ok_or_else(|| format!("not a Minecraft texture URL: {url}"))?;
    let file = cache_dir.join("skins").join(format!("{hash}.png"));
    if let Ok(bytes) = std::fs::read(&file)
        && let Ok(skin) = decode(&bytes, slim)
    {
        return Ok(skin);
    }
    let response = crate::http::client()
        .get(format!("https://textures.minecraft.net/texture/{hash}"))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| format!("download failed: {e}"))?;
    if response
        .content_length()
        .is_some_and(|n| n as usize > MAX_BYTES)
    {
        return Err("skin download too large".into());
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|e| format!("download failed: {e}"))?;
    let skin = decode(&bytes, slim)?;
    if let Err(e) = crate::fs::write_atomic(&file, &bytes) {
        tracing::warn!("could not cache skin: {e}");
    }
    Ok(skin)
}

/// The texture hash, only for Mojang's texture host. Profiles list `http://` URLs; the hash is
/// re-requested over HTTPS. Hex only, so it is safe as a file name.
fn texture_hash(url: &str) -> Option<&str> {
    let hash = url
        .strip_prefix("https://textures.minecraft.net/texture/")
        .or_else(|| url.strip_prefix("http://textures.minecraft.net/texture/"))?;
    (!hash.is_empty() && hash.len() <= 128 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
        .then_some(hash)
}

/// Legacy 64×32 skins have no separate left arm/leg: Minecraft mirrors the right ones.
fn legacy_to_modern(top_half: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; SIZE * SIZE * 4];
    out[..top_half.len()].copy_from_slice(top_half);
    mirror_limb(&mut out, (0, 16), (16, 48)); // right leg → left leg
    mirror_limb(&mut out, (40, 16), (32, 48)); // right arm → left arm
    out
}

/// Copies a 4×12×4 limb box, mirrored: each face flipped horizontally, outer side faces swapped.
fn mirror_limb(px: &mut [u8], (su, sv): (usize, usize), (du, dv): (usize, usize)) {
    // (src x, src y, dst x, dst y, w, h) relative to the box origin.
    const FACES: [(usize, usize, usize, usize, usize, usize); 6] = [
        (4, 0, 4, 0, 4, 4),    // top
        (8, 0, 8, 0, 4, 4),    // bottom
        (8, 4, 0, 4, 4, 12),   // left side → right side
        (4, 4, 4, 4, 4, 12),   // front
        (0, 4, 8, 4, 4, 12),   // right side → left side
        (12, 4, 12, 4, 4, 12), // back
    ];
    for (sx, sy, dx, dy, w, h) in FACES {
        for y in 0..h {
            for x in 0..w {
                let s = ((sv + sy + y) * SIZE + su + sx + (w - 1 - x)) * 4;
                let d = ((dv + dy + y) * SIZE + du + dx + x) * 4;
                let pixel: [u8; 4] = px[s..s + 4].try_into().unwrap();
                px[d..d + 4].copy_from_slice(&pixel);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32, color: png::ColorType, pixel: impl Fn(u32, u32) -> Vec<u8>) -> Vec<u8> {
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(color);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().unwrap();
        let pixel = &pixel;
        let data: Vec<u8> = (0..h)
            .flat_map(|y| (0..w).flat_map(move |x| pixel(x, y)))
            .collect();
        writer.write_image_data(&data).unwrap();
        drop(writer);
        out
    }

    fn at(skin: &Skin, x: usize, y: usize) -> [u8; 4] {
        let i = (y * SIZE + x) * 4;
        skin.rgba[i..i + 4].try_into().unwrap()
    }

    #[test]
    fn decodes_a_modern_rgba_skin() {
        let bytes = png(64, 64, png::ColorType::Rgba, |x, y| {
            vec![x as u8, y as u8, 7, 200]
        });
        let skin = decode(&bytes, true).unwrap();
        assert_eq!(skin.rgba.len(), 64 * 64 * 4);
        assert_eq!(at(&skin, 10, 20), [10, 20, 7, 200]);
        assert!(skin.slim);
    }

    #[test]
    fn rgb_skins_become_opaque() {
        let bytes = png(64, 64, png::ColorType::Rgb, |_, _| vec![1, 2, 3]);
        assert_eq!(at(&decode(&bytes, false).unwrap(), 0, 0), [1, 2, 3, 255]);
    }

    #[test]
    fn rejects_wrong_sizes_garbage_and_huge_files() {
        let wrong = png(32, 32, png::ColorType::Rgba, |_, _| vec![0; 4]);
        assert!(decode(&wrong, false).unwrap_err().contains("size"));
        assert!(decode(b"not a png at all", false).is_err());
        assert!(
            decode(&vec![0u8; MAX_BYTES + 1], false)
                .unwrap_err()
                .contains("too large")
        );
    }

    #[test]
    fn only_mojang_texture_urls_are_fetched() {
        assert_eq!(
            texture_hash("http://textures.minecraft.net/texture/ab12"),
            Some("ab12")
        );
        assert!(texture_hash(STEVE_URL).is_some());
        for bad in [
            "https://evil.example/texture/ab12",
            "https://textures.minecraft.net/texture/../x",
            "https://textures.minecraft.net/texture/",
        ] {
            assert_eq!(texture_hash(bad), None, "{bad}");
        }
    }

    #[test]
    fn legacy_skins_get_mirrored_left_limbs() {
        // Right-leg front face (x 4..8, y 20..32) gets a distinct left and right column.
        let bytes = png(64, 32, png::ColorType::Rgba, |x, y| {
            let marker = match (x, y) {
                (4, 20..32) => 1,
                (7, 20..32) => 2,
                _ => 0,
            };
            vec![marker, 0, 0, 255]
        });
        let skin = decode(&bytes, false).unwrap();
        assert_eq!(skin.rgba.len(), 64 * 64 * 4);
        // Left-leg front face starts at (20, 52): columns arrive mirrored.
        assert_eq!(at(&skin, 23, 52)[0], 1);
        assert_eq!(at(&skin, 20, 52)[0], 2);
    }
}
