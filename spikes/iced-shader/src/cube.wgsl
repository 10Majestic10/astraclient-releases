struct Uniforms {
    mvp: mat4x4<f32>,
    model: mat4x4<f32>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var tex: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
};

@vertex
fn vs_main(@location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) uv: vec2<f32>) -> VsOut {
    var o: VsOut;
    o.clip = u.mvp * vec4<f32>(pos * 0.8, 1.0);
    o.normal = (u.model * vec4<f32>(normal, 0.0)).xyz;
    o.uv = uv;
    return o;
}

@fragment
fn fs_main(i: VsOut) -> @location(0) vec4<f32> {
    let n = normalize(i.normal);
    let key = max(dot(n, normalize(vec3<f32>(0.4, 0.7, 0.6))), 0.0);
    // Rim light from behind-left in a soft violet, like the planned skin lighting.
    let rim = pow(1.0 - max(n.z, 0.0), 3.0) * 0.25;
    let base = textureSample(tex, samp, i.uv).rgb;
    let color = base * (0.35 + 0.65 * key) + vec3<f32>(0.55, 0.36, 0.96) * rim;
    return vec4<f32>(color, 1.0);
}
