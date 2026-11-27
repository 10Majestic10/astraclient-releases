//! Player model geometry in Minecraft's skin layout (64×64), built once per arm model.
//!
//! Units are skin pixels, origin between the feet, the player faces +z (toward the camera).
//! The character's right side is at -x (the viewer's left), as in the game.

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    /// 1.0 for the outer (hat/jacket/sleeve) layer: transparent pixels are cut out.
    pub overlay: f32,
}

const TEX: f32 = 64.0;

/// Corners (TL, TR, BR, BL as seen from outside), normal, texture rect (u, v, w, h) in pixels.
type Face = ([[f32; 3]; 4], [f32; 3], [f32; 4]);

/// One box of the model: geometry position/size and its texture origin.
struct Part {
    at: [f32; 3],
    size: [f32; 3],
    uv: [f32; 2],
    overlay_uv: [f32; 2],
    /// How far the outer layer stands off the base box (Minecraft: 0.5 head, 0.25 body/limbs).
    inflate: f32,
}

pub fn build(slim: bool) -> Vec<Vertex> {
    let arm = if slim { 3.0 } else { 4.0 };
    let parts = [
        Part {
            at: [-4.0, 24.0, -4.0],
            size: [8.0, 8.0, 8.0],
            uv: [0.0, 0.0],
            overlay_uv: [32.0, 0.0],
            inflate: 0.5,
        },
        Part {
            at: [-4.0, 12.0, -2.0],
            size: [8.0, 12.0, 4.0],
            uv: [16.0, 16.0],
            overlay_uv: [16.0, 32.0],
            inflate: 0.25,
        },
        Part {
            at: [-4.0 - arm, 12.0, -2.0],
            size: [arm, 12.0, 4.0],
            uv: [40.0, 16.0],
            overlay_uv: [40.0, 32.0],
            inflate: 0.25,
        },
        Part {
            at: [4.0, 12.0, -2.0],
            size: [arm, 12.0, 4.0],
            uv: [32.0, 48.0],
            overlay_uv: [48.0, 48.0],
            inflate: 0.25,
        },
        Part {
            at: [-4.0, 0.0, -2.0],
            size: [4.0, 12.0, 4.0],
            uv: [0.0, 16.0],
            overlay_uv: [0.0, 32.0],
            inflate: 0.25,
        },
        Part {
            at: [0.0, 0.0, -2.0],
            size: [4.0, 12.0, 4.0],
            uv: [16.0, 48.0],
            overlay_uv: [0.0, 48.0],
            inflate: 0.25,
        },
    ];
    let mut out = Vec::with_capacity(parts.len() * 2 * 36);
    for p in &parts {
        cuboid(&mut out, p.at, p.size, p.uv, 0.0, 0.0);
        cuboid(&mut out, p.at, p.size, p.overlay_uv, p.inflate, 1.0);
    }
    out
}

/// Cape behind the back, hanging from the shoulders and swung slightly backwards, as worn
/// standing still in the game. `overlay = 2` marks cape vertices (cape texture, 64x32 layout).
pub fn cape() -> Vec<Vertex> {
    const TILT: f32 = 0.14;
    let mut out = Vec::with_capacity(36);
    // Built facing +z with its top edge at y = 0; the outer side (texture at 1,1) is its front.
    cuboid(
        &mut out,
        [-5.0, -16.0, 0.0],
        [10.0, 16.0, 1.0],
        [0.0, 0.0],
        0.0,
        2.0,
    );
    let (s, c) = TILT.sin_cos();
    let turn = |[x, y, z]: [f32; 3]| {
        // Half a turn round y (outer side faces backwards), then tilt the bottom backwards.
        let (x, z) = (-x, -z);
        [x, y * c - z * s, y * s + z * c]
    };
    for v in &mut out {
        let [x, y, z] = turn(v.pos);
        v.pos = [x, y + 24.0, z - 2.0];
        v.normal = turn(v.normal);
        // The cape texture is 64x32: v counts in 32nds, not 64ths.
        v.uv[1] *= 2.0;
    }
    out
}

/// Six faces of one box. Texture rects follow the standard box layout:
/// top/bottom in the first row, then right · front · left · back.
fn cuboid(
    out: &mut Vec<Vertex>,
    at: [f32; 3],
    size: [f32; 3],
    uv: [f32; 2],
    inflate: f32,
    overlay: f32,
) {
    let [w, h, d] = size;
    let (x0, y0, z0) = (at[0] - inflate, at[1] - inflate, at[2] - inflate);
    let (x1, y1, z1) = (
        at[0] + w + inflate,
        at[1] + h + inflate,
        at[2] + d + inflate,
    );
    let [u, v] = uv;
    // (corners TL, TR, BR, BL as seen from outside, normal, texture rect u, v, w, h)
    let faces: [Face; 6] = [
        // front (+z): image left = character's right (-x)
        (
            [[x0, y1, z1], [x1, y1, z1], [x1, y0, z1], [x0, y0, z1]],
            [0.0, 0.0, 1.0],
            [u + d, v + d, w, h],
        ),
        // back (-z)
        (
            [[x1, y1, z0], [x0, y1, z0], [x0, y0, z0], [x1, y0, z0]],
            [0.0, 0.0, -1.0],
            [u + 2.0 * d + w, v + d, w, h],
        ),
        // character's right side (-x)
        (
            [[x0, y1, z0], [x0, y1, z1], [x0, y0, z1], [x0, y0, z0]],
            [-1.0, 0.0, 0.0],
            [u, v + d, d, h],
        ),
        // character's left side (+x)
        (
            [[x1, y1, z1], [x1, y1, z0], [x1, y0, z0], [x1, y0, z1]],
            [1.0, 0.0, 0.0],
            [u + d + w, v + d, d, h],
        ),
        // top (+y): image top = back
        (
            [[x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1]],
            [0.0, 1.0, 0.0],
            [u + d, v, w, d],
        ),
        // bottom (-y)
        (
            [[x0, y0, z1], [x1, y0, z1], [x1, y0, z0], [x0, y0, z0]],
            [0.0, -1.0, 0.0],
            [u + d + w, v, w, d],
        ),
    ];
    for (corners, normal, [fu, fv, fw, fh]) in faces {
        let uvs = [[fu, fv], [fu + fw, fv], [fu + fw, fv + fh], [fu, fv + fh]];
        for i in [0, 1, 2, 0, 2, 3] {
            out.push(Vertex {
                pos: corners[i],
                normal,
                uv: [uvs[i][0] / TEX, uvs[i][1] / TEX],
                overlay,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twelve_boxes_with_uvs_inside_the_texture() {
        let v = build(false);
        assert_eq!(v.len(), 12 * 6 * 6);
        assert!(
            v.iter()
                .all(|v| v.uv.iter().all(|c| (0.0..=1.0).contains(c)))
        );
    }

    #[test]
    fn head_front_samples_the_face_square() {
        // First 6 vertices: head base layer, front face → skin pixels (8..16, 8..16).
        let v = build(false);
        let (us, vs): (Vec<f32>, Vec<f32>) = v[..6]
            .iter()
            .map(|v| (v.uv[0] * 64.0, v.uv[1] * 64.0))
            .unzip();
        assert_eq!(us.iter().cloned().fold(f32::MAX, f32::min), 8.0);
        assert_eq!(us.iter().cloned().fold(f32::MIN, f32::max), 16.0);
        assert_eq!(vs.iter().cloned().fold(f32::MAX, f32::min), 8.0);
        assert!(
            v[..6]
                .iter()
                .all(|v| v.normal == [0.0, 0.0, 1.0] && v.overlay == 0.0)
        );
    }

    #[test]
    fn cape_hangs_behind_the_back_from_the_shoulders() {
        let v = cape();
        assert_eq!(v.len(), 36);
        assert!(v.iter().all(|v| v.overlay == 2.0 && v.pos[2] < -1.9));
        assert!(
            v.iter()
                .all(|v| v.uv.iter().all(|c| (0.0..=1.0).contains(c)))
        );
        let top = v.iter().map(|v| v.pos[1]).fold(f32::MIN, f32::max);
        assert!((24.0..24.2).contains(&top), "top at {top}");
        // The outer side (texture rect starting at 1/64, 1/32) faces away from the player.
        let outer: Vec<_> = v.iter().filter(|v| v.normal[2] < -0.9).collect();
        assert!(outer.iter().any(|v| (v.uv[0] * 64.0 - 1.0).abs() < 1e-4
            && (v.uv[1] * 32.0 - 1.0).abs() < 1e-4));
    }

    #[test]
    fn slim_arms_are_narrower_and_model_stands_on_the_ground() {
        let width = |slim| {
            let v = build(slim);
            let xs = v.iter().filter(|v| v.overlay == 0.0).map(|v| v.pos[0]);
            xs.clone().fold(f32::MIN, f32::max) - xs.fold(f32::MAX, f32::min)
        };
        assert_eq!(width(false), 16.0);
        assert_eq!(width(true), 14.0);
        let base_min_y = build(false)
            .iter()
            .filter(|v| v.overlay == 0.0)
            .map(|v| v.pos[1])
            .fold(f32::MAX, f32::min);
        assert_eq!(base_min_y, 0.0);
    }
}
