struct Uniforms {
    mvp: mat4x4<f32>,
    model: mat4x4<f32>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var skin: texture_2d<f32>;
@group(0) @binding(2) var nearest: sampler;
@group(0) @binding(3) var cape: texture_2d<f32>;

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) overlay: f32,
};

@vertex
fn vs_main(
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) overlay: f32,
) -> VsOut {
    var o: VsOut;
    o.clip = u.mvp * vec4<f32>(pos, 1.0);
    o.normal = (u.model * vec4<f32>(normal, 0.0)).xyz;
    o.uv = uv;
    o.overlay = overlay;
    return o;
}

@fragment
fn fs_main(i: VsOut) -> @location(0) vec4<f32> {
    let skin_texel = textureSample(skin, nearest, i.uv);
    let cape_texel = textureSample(cape, nearest, i.uv);
    // overlay 2 = cape vertices (own texture); both are sampled for uniform control flow.
    let is_cape = i.overlay > 1.5;
    let texel = select(skin_texel, cape_texel, is_cape);
    if (is_cape && texel.a < 0.1) {
        discard;
    }
    // Outer layer: transparent pixels are holes. Base layer ignores alpha, as in the game.
    if (i.overlay > 0.5 && i.overlay < 1.5 && texel.a < 0.5) {
        discard;
    }
    let n = normalize(i.normal);
    let key = max(dot(n, normalize(vec3<f32>(0.45, 0.70, 0.55))), 0.0);
    let fill = max(dot(n, normalize(vec3<f32>(-0.60, 0.15, 0.35))), 0.0);
    // Soft violet edge light so the figure separates from the dark stage (no glow).
    let rim = pow(1.0 - max(n.z, 0.0), 3.0);
    let light = 0.50 + 0.42 * key + 0.10 * fill;
    let color = texel.rgb * light + vec3<f32>(0.55, 0.42, 1.0) * rim * 0.14;
    return vec4<f32>(color, 1.0);
}
