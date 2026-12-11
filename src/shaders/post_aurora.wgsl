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

    let wave1 = sin(in.uv.x * 5.0 + u.time * 0.55 + sin(in.uv.y * 3.0 + u.time * 0.3));
    let wave2 = cos(in.uv.x * 8.0 - u.time * 0.4 + in.uv.y * 4.0);
    let band1 = exp(-abs(in.uv.y - (0.28 + 0.10 * wave1)) * 7.5);
    let band2 = exp(-abs(in.uv.y - (0.62 + 0.12 * wave2)) * 6.5);

    let c1 = vec3<f32>(0.10, 0.92, 0.62) * band1;
    let c2 = vec3<f32>(0.42, 0.45, 1.0) * band2;
    let shimmer = 0.8 + 0.2 * sin(in.uv.x * 24.0 + u.time * 2.5);

    let aurora = (c1 + c2) * shimmer * (0.12 + 0.09 * u.keystroke_pulse);
    return vec4<f32>(base.rgb + aurora, base.a);
}
