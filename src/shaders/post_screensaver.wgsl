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

fn pal(t: f32) -> vec3<f32> {
    return 0.5 + 0.5 * cos(6.28318 * (vec3<f32>(1.0) * t + vec3<f32>(0.0, 0.33, 0.67)));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - 0.5) * vec2<f32>(aspect, 1.0);
    let r = length(p);
    let a = atan2(p.y, p.x);

    // 8-fold kaleidoscope fold
    let seg = 6.28318 / 8.0;
    let ka = abs(((a % seg) + seg) % seg - seg * 0.5);
    let kp = vec2<f32>(cos(ka), sin(ka)) * r;

    let v = sin(kp.x * 10.0 + u.time * 1.4) + cos(kp.y * 10.0 - u.time * 1.1) + sin(r * 14.0 - u.time * 2.2);
    let col = pal(v * 0.25 + u.time * 0.12);

    let base = textureSample(scene_tex, scene_sampler, in.uv);
    return vec4<f32>(mix(base.rgb * 0.25, col * 0.65, 0.72), base.a);
}
