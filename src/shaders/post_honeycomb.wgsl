// Hivemind: Hive's TUI look. Colours are left as drawn; only a soft honey
// cursor glow and brief error/success tints.

struct Uniforms {
    resolution: vec2<f32>,
    time: f32,
    dt: f32,
    cursor_pos: vec2<f32>,
    cursor_vel: vec2<f32>,
    keystroke_pulse: f32,
    error_pulse: f32,
    success_pulse: f32,
    fx_kind: f32,
    fx_pulse: f32,
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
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
    let scene = textureSampleLevel(scene_tex, scene_sampler, in.uv, 0.0);
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);

    // Hive's look: leave colours exactly as drawn, with a soft honey cursor glow.
    let honey = vec3<f32>(0.96, 0.72, 0.20);
    var col = scene.rgb;
    let dc = length((in.uv - u.cursor_pos) * vec2<f32>(aspect, 1.0));
    col += honey * exp(-dc * 16.0) * (0.03 + 0.06 * u.keystroke_pulse);
    col += vec3<f32>(0.94, 0.39, 0.47) * u.error_pulse * 0.08;
    col += vec3<f32>(0.43, 0.78, 0.55) * u.success_pulse * 0.05;

    return vec4<f32>(col, scene.a);
}
