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
    var col = textureSample(scene_tex, scene_sampler, in.uv);

    // Subtle cursor aura
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let d = length((in.uv - u.cursor_pos) * vec2<f32>(aspect, 1.0));
    let glow = exp(-d * 18.0) * (0.04 + 0.05 * u.keystroke_pulse + 0.14 * u.fx_pulse);
    var tint = vec3<f32>(0.35, 0.85, 1.0);
    if (abs(u.fx_kind - 2.0) < 0.2 && u.fx_pulse > 0.01) {
        tint = vec3<f32>(1.0, 0.25, 0.42);
    } else if (abs(u.fx_kind - 1.0) < 0.2 && u.fx_pulse > 0.01) {
        tint = vec3<f32>(0.25, 0.95, 0.62);
    } else if (abs(u.fx_kind - 4.0) < 0.2 && u.fx_pulse > 0.01) {
        tint = vec3<f32>(1.0, 0.82, 0.28);
    }
    let ring = exp(-abs(d - (1.0 - u.fx_pulse) * 0.9) * 14.0) * u.fx_pulse * 0.14;
    col = vec4<f32>(col.rgb + tint * (glow + ring), col.a);
    return col;
}
