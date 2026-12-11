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

    // 3D perspective synthwave grid in the lower half
    let horizon = 0.48;
    var grid_glow = vec3<f32>(0.0);
    if (in.uv.y > horizon) {
        let py = max(in.uv.y - horizon, 0.015);
        let z = 0.25 / py;
        let gx = (in.uv.x - 0.5) * z * 2.2;
        let gz = z - u.time * (1.8 + 0.8 * u.keystroke_pulse);

        let lx = abs(fract(gx) - 0.5);
        let lz = abs(fract(gz) - 0.5);
        let line_x = smoothstep(0.055, 0.0, lx);
        let line_z = smoothstep(0.065, 0.0, lz);
        let grid = max(line_x, line_z) * smoothstep(horizon, horizon + 0.14, in.uv.y);

        let neon = mix(vec3<f32>(1.0, 0.18, 0.62), vec3<f32>(0.15, 0.92, 1.0), clamp(py * 1.8, 0.0, 1.0));
        grid_glow = neon * grid * (0.14 + 0.12 * u.keystroke_pulse);
    }

    // Horizon laser line
    let h_line = exp(-abs(in.uv.y - horizon) * 140.0) * 0.18;
    let h_col = vec3<f32>(1.0, 0.35, 0.78) * h_line;

    return vec4<f32>(base.rgb + grid_glow + h_col, base.a);
}
