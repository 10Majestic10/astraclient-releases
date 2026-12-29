//! BGRA (as the window capture delivers it) to NV12 (what H.264 encoders take), scaled to the
//! encoder size in the same pass. BT.709, limited range – what players assume for HD video.

use rayon::prelude::*;

/// Encoder size for a window of `w`×`h` and a target height (`None`: the window's own size).
/// Even numbers (NV12 needs them), never larger than the window.
pub fn target_size(w: u32, h: u32, height: Option<u32>) -> (u32, u32) {
    let even = |v: u32| (v.max(2)) & !1;
    match height {
        Some(t) if t < h => {
            let tw = (u64::from(w) * u64::from(t) / u64::from(h.max(1))) as u32;
            (even(tw), even(t))
        }
        _ => (even(w), even(h)),
    }
}

/// `src`: BGRA rows of `stride` bytes. `out` gets `dw*dh*3/2` bytes (Y plane, then UV).
pub fn bgra_to_nv12(
    src: &[u8],
    sw: u32,
    sh: u32,
    stride: usize,
    dw: u32,
    dh: u32,
    out: &mut Vec<u8>,
) {
    let (sw, sh, dw, dh) = (sw as usize, sh as usize, dw as usize, dh as usize);
    out.resize(dw * dh * 3 / 2, 0);
    let (y_plane, uv_plane) = out.split_at_mut(dw * dh);
    // Source column/row per destination pixel (nearest; downscaling averages a 2×2 block below).
    let xs: Vec<usize> = (0..dw).map(|x| (x * sw / dw).min(sw - 1)).collect();
    let ys: Vec<usize> = (0..dh).map(|y| (y * sh / dh).min(sh - 1)).collect();
    let down = dw < sw;
    let px = |x: usize, y: usize| -> (i32, i32, i32) {
        let p = y * stride + x * 4;
        if down {
            let (x1, y1) = ((x + 1).min(sw - 1), (y + 1).min(sh - 1));
            let q = [
                p,
                y * stride + x1 * 4,
                y1 * stride + x * 4,
                y1 * stride + x1 * 4,
            ];
            let s = |c: usize| q.iter().map(|&i| i32::from(src[i + c])).sum::<i32>() / 4;
            (s(2), s(1), s(0))
        } else {
            (
                i32::from(src[p + 2]),
                i32::from(src[p + 1]),
                i32::from(src[p]),
            )
        }
    };
    y_plane
        .par_chunks_mut(dw)
        .enumerate()
        .for_each(|(row, line)| {
            let sy = ys[row];
            for (x, v) in line.iter_mut().enumerate() {
                let (r, g, b) = px(xs[x], sy);
                *v = (16 + ((47 * r + 157 * g + 16 * b + 128) >> 8)).clamp(16, 235) as u8;
            }
        });
    uv_plane
        .par_chunks_mut(dw)
        .enumerate()
        .for_each(|(row, line)| {
            let sy = ys[row * 2];
            for x in 0..dw / 2 {
                let (r, g, b) = px(xs[x * 2], sy);
                line[x * 2] =
                    (128 + ((-26 * r - 87 * g + 112 * b + 128) >> 8)).clamp(16, 240) as u8;
                line[x * 2 + 1] =
                    (128 + ((112 * r - 102 * g - 10 * b + 128) >> 8)).clamp(16, 240) as u8;
            }
        });
}

/// Small RGB thumbnail (for the clip library) from a BGRA frame: `tw` wide, height by aspect.
pub fn thumbnail(src: &[u8], sw: u32, sh: u32, stride: usize, tw: u32) -> (u32, u32, Vec<u8>) {
    let th = ((u64::from(tw) * u64::from(sh) / u64::from(sw.max(1))) as u32).max(1);
    let mut out = Vec::with_capacity((tw * th * 3) as usize);
    for y in 0..th as usize {
        let sy = (y * sh as usize / th as usize).min(sh as usize - 1);
        for x in 0..tw as usize {
            let sx = (x * sw as usize / tw as usize).min(sw as usize - 1);
            let p = sy * stride + sx * 4;
            out.extend_from_slice(&[src[p + 2], src[p + 1], src[p]]);
        }
    }
    (tw, th, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_even_and_keep_the_aspect() {
        assert_eq!(target_size(1921, 1081, None), (1920, 1080));
        assert_eq!(target_size(2560, 1440, Some(720)), (1280, 720));
        assert_eq!(
            target_size(854, 480, Some(1080)),
            (854, 480),
            "never upscaled"
        );
        assert_eq!(target_size(1366, 768, Some(720)), (1280, 720));
    }

    #[test]
    fn colours_land_in_limited_range() {
        // 4×2 pixels: white, black, red, green / blue twice, grey twice.
        let px: [[u8; 4]; 8] = [
            [255, 255, 255, 255],
            [0, 0, 0, 255],
            [0, 0, 255, 255],
            [0, 255, 0, 255],
            [255, 0, 0, 255],
            [255, 0, 0, 255],
            [128, 128, 128, 255],
            [128, 128, 128, 255],
        ];
        let src: Vec<u8> = px.iter().flatten().copied().collect();
        let mut out = Vec::new();
        bgra_to_nv12(&src, 4, 2, 16, 4, 2, &mut out);
        assert_eq!(out.len(), 12);
        assert_eq!((out[0], out[1]), (235, 16), "white and black luma");
        assert!(out[2] < out[3], "green is brighter than red");
        // Red pixel at (2,0): V (Cr) high.
        assert!(out[8 + 3] > 200);
        let mut half = Vec::new();
        bgra_to_nv12(&src, 4, 2, 16, 2, 2, &mut half);
        assert_eq!(half.len(), 6);
    }
}
