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

fn hash11(p: f32) -> f32 {
    return fract(sin(p * 127.1) * 43758.5453123);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let t_step = floor(u.time * 16.0);
    let band = floor(in.uv.y * 28.0);
    let rnd = hash11(band + t_step * 7.3);

    let active_glitch = step(0.88 - 0.25 * u.keystroke_pulse - 0.35 * u.error_pulse, rnd);
    let jitter = (hash11(band * 3.1 + t_step) - 0.5) * (0.012 + 0.025 * u.error_pulse) * active_glitch;

    let uv = clamp(vec2<f32>(in.uv.x + jitter, in.uv.y), vec2<f32>(0.0), vec2<f32>(1.0));
    let split = 0.0012 + 0.004 * active_glitch;

    let r = textureSample(scene_tex, scene_sampler, clamp(uv + vec2<f32>(split, 0.0), vec2<f32>(0.0), vec2<f32>(1.0))).r;
    let g = textureSample(scene_tex, scene_sampler, uv).g;
    let b = textureSample(scene_tex, scene_sampler, clamp(uv - vec2<f32>(split, 0.0), vec2<f32>(0.0), vec2<f32>(1.0))).b;
    let a = textureSample(scene_tex, scene_sampler, uv).a;

    let scan = 0.96 + 0.04 * sin(in.uv.y * u.resolution.y * 2.5);
    return vec4<f32>(vec3<f32>(r, g, b) * scan, a);
}
