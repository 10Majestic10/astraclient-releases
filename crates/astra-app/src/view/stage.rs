//! The stage backdrop shared by every page: generated light, floor glow and star dust.

use iced::Color;
use iced::widget::image;

use crate::theme::color;

/// Stage background, generated once at startup (DESIGN.md §5): vertical gradient, soft light where
/// the figure stands, a faint floor glow and sparse star dust. iced has no radial gradients and
/// the image is static, so baking it is both the cheapest and the most exact option.
pub fn background() -> image::Handle {
    const W: u32 = 1280;
    const H: u32 = 800;
    let mut px = Vec::with_capacity((W * H * 4) as usize);
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let mix =
        |a: Color, b: Color, t: f32| [lerp(a.r, b.r, t), lerp(a.g, b.g, t), lerp(a.b, b.b, t)];
    // CSS-like "radial-gradient(ellipse rx ry at cx cy, color, transparent 70%)".
    let glow = |x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32| {
        let d = (((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2)).sqrt();
        (1.0 - d / 0.7).max(0.0)
    };
    let mut seed: u32 = 0x9E37_79B9;
    let mut noise = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    for j in 0..H {
        let y = j as f32 / H as f32;
        let base = if y < 0.6 {
            mix(color::STAGE_TOP, color::STAGE_MID, y / 0.6)
        } else {
            mix(color::STAGE_MID, color::STAGE_BOTTOM, (y - 0.6) / 0.4)
        };
        for i in 0..W {
            let x = i as f32 / W as f32;
            let light = glow(x, y, 0.36, 0.44, 0.46, 0.58) * color::STAGE_LIGHT.a;
            let floor = glow(x, y, 0.36, 1.0, 0.70, 0.40) * color::STAGE_FLOOR_LIGHT.a;
            let mut c = [0.0; 3];
            for (k, (l, f)) in [
                (color::STAGE_LIGHT.r, color::STAGE_FLOOR_LIGHT.r),
                (color::STAGE_LIGHT.g, color::STAGE_FLOOR_LIGHT.g),
                (color::STAGE_LIGHT.b, color::STAGE_FLOOR_LIGHT.b),
            ]
            .into_iter()
            .enumerate()
            {
                let v = lerp(lerp(base[k], f, floor), l, light);
                // ±0.5/255 dither: no visible banding in the large dark gradient.
                c[k] = (v * 255.0 + noise() - 0.5).clamp(0.0, 255.0);
            }
            px.extend_from_slice(&[c[0] as u8, c[1] as u8, c[2] as u8, 255]);
        }
    }
    // Sparse, static star dust.
    for _ in 0..46 {
        let (sx, sy) = (noise() * W as f32, noise() * H as f32);
        let (radius, alpha) = (0.5 + noise() * 0.9, 0.08 + noise() * 0.25);
        for dy in -2..=2 {
            for dx in -2..=2 {
                let (x, y) = (sx as i32 + dx, sy as i32 + dy);
                if x < 0 || y < 0 || x >= W as i32 || y >= H as i32 {
                    continue;
                }
                let d = ((dx * dx + dy * dy) as f32).sqrt();
                let a = alpha * (1.0 - d / (radius + 1.0)).max(0.0);
                let i = ((y as u32 * W + x as u32) * 4) as usize;
                for v in &mut px[i..i + 3] {
                    *v = (*v as f32 + (255.0 - *v as f32) * a) as u8;
                }
            }
        }
    }
    image::Handle::from_rgba(W, H, px)
}

#[cfg(test)]
mod tests {
    #[test]
    fn background_has_light_where_the_figure_stands() {
        let iced::widget::image::Handle::Rgba {
            width,
            height,
            pixels,
            ..
        } = super::background()
        else {
            panic!("expected raw rgba");
        };
        assert_eq!(pixels.len(), (width * height * 4) as usize);
        let at = |x: u32, y: u32| {
            let i = ((y * width + x) * 4) as usize;
            pixels[i] as u32 + pixels[i + 1] as u32 + pixels[i + 2] as u32
        };
        let (cx, cy) = ((width as f32 * 0.36) as u32, (height as f32 * 0.44) as u32);
        assert!(
            at(cx, cy) > at(width - 2, 2) + 30,
            "spotlight not brighter than the corner"
        );
    }
}
