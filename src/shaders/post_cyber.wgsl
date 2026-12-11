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
    let base = textureSample(scene_tex, scene_sampler, in.uv);

    // Subtle edge vignette that reacts to keystrokes and command exit status
    let edge = length(in.uv - vec2<f32>(0.5, 0.5)) * 1.414;
    let edge_mask = smoothstep(0.55, 1.15, edge);

    let key_tint = vec3<f32>(0.25, 0.85, 1.0) * (0.06 * u.keystroke_pulse) * edge_mask;
    let err_tint = vec3<f32>(1.0, 0.22, 0.35) * (0.28 * u.error_pulse) * edge_mask;
    let ok_tint = vec3<f32>(0.25, 0.95, 0.55) * (0.20 * u.success_pulse) * edge_mask;

    // Cursor energy ring
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let d = length((in.uv - u.cursor_pos) * vec2<f32>(aspect, 1.0));
    let speed = length(u.cursor_vel);
    let cursor_glow = exp(-d * 16.0) * (0.06 + min(speed * 0.12, 0.12) + 0.06 * u.keystroke_pulse + 0.16 * u.fx_pulse);
    let fx_ring = exp(-abs(edge - (1.0 - u.fx_pulse) * 1.3) * 10.0) * u.fx_pulse * 0.18;
    var fx_col = vec3<f32>(0.45, 0.92, 1.0);
    if (abs(u.fx_kind - 2.0) < 0.2) { fx_col = vec3<f32>(1.0, 0.22, 0.35); }
    else if (abs(u.fx_kind - 1.0) < 0.2) { fx_col = vec3<f32>(0.25, 0.95, 0.55); }
    else if (abs(u.fx_kind - 4.0) < 0.2) { fx_col = vec3<f32>(1.0, 0.82, 0.25); }

    let final_rgb = base.rgb + key_tint + err_tint + ok_tint + vec3<f32>(0.45, 0.92, 1.0) * cursor_glow + fx_col * fx_ring;
    return vec4<f32>(final_rgb, base.a);
}
