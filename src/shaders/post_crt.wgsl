struct Uniforms {
    resolution: vec2<f32>,
    time: f32,
    dt: f32,
    cursor_pos: vec2<f32>,
    cursor_vel: vec2<f32>,
    keystroke_pulse: f32,
    error_pulse: f32,
    success_pulse: f32,
    _pad: f32,
};

@group(0) @binding(0) var scene_tex: texture_2d<f32>;
@group(0) @binding(1) var scene_sampler: sampler;
@group(0) @binding(2) var<uniform> u: Uniforms;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    var p = vec2<f32>(0.0, 0.0);
    if (vid == 1u) { p = vec2<f32>(2.0, 0.0); }
    if (vid == 2u) { p = vec2<f32>(0.0, 2.0); }
    var out: VsOut;
    out.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    out.uv = vec2<f32>(p.x, 1.0 - p.y);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // Gentle barrel curvature
    let centered = in.uv * 2.0 - 1.0;
    let r2 = dot(centered, centered);
    let curved_uv = centered * (1.0 + 0.025 * r2) * 0.5 + 0.5;

    if (curved_uv.x < 0.0 || curved_uv.x > 1.0 || curved_uv.y < 0.0 || curved_uv.y > 1.0) {
        return vec4<f32>(0.02, 0.02, 0.03, 1.0);
    }

    // Subtle chromatic aberration
    let ca = 0.0009 * (1.0 + 1.5 * u.error_pulse);
    let r = textureSample(scene_tex, scene_sampler, curved_uv + vec2<f32>(ca, 0.0)).r;
    let g = textureSample(scene_tex, scene_sampler, curved_uv).g;
    let b = textureSample(scene_tex, scene_sampler, curved_uv - vec2<f32>(ca, 0.0)).b;
    let a = textureSample(scene_tex, scene_sampler, curved_uv).a;

    // Scanlines
    let scan = 0.94 + 0.06 * sin(curved_uv.y * u.resolution.y * 3.14159);
    // Vignette
    let vig = 1.0 - 0.18 * r2;

    return vec4<f32>(vec3<f32>(r, g, b) * scan * vig, a);
}
