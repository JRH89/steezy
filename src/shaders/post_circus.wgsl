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

fn hash21(p: vec2<f32>) -> vec2<f32> {
    let p3 = fract(vec3<f32>(p.xyx) * vec3<f32>(0.1031, 0.1030, 0.0973));
    let d = p3 + dot(p3, p3.yzx + 33.33);
    return fract((d.xx + d.yz) * d.zy);
}

fn pal(t: f32) -> vec3<f32> {
    return 0.5 + 0.5 * cos(6.28318 * (vec3<f32>(1.0) * t + vec3<f32>(0.0, 0.33, 0.67)));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let centered = (in.uv - 0.5) * vec2<f32>(aspect, 1.0);
    let r = length(centered);
    let angle = atan2(centered.y, centered.x);

    // Gentle carnival bounce on keystrokes
    let bounce = sin(in.uv.x * 12.0 + u.time * 4.0) * (0.001 + 0.003 * u.keystroke_pulse);
    let uv = clamp(in.uv + vec2<f32>(0.0, bounce), vec2<f32>(0.0), vec2<f32>(1.0));
    let base = textureSample(scene_tex, scene_sampler, uv);

    // Spinning big-top radial stripes
    let stripes = 0.5 + 0.5 * sin(angle * 12.0 + u.time * 2.4);
    let stripe_col = pal(angle / 6.28318 + u.time * 0.25);
    let big_top = stripe_col * stripes * smoothstep(0.15, 0.95, r) * (0.07 + 0.06 * u.keystroke_pulse);

    // Falling confetti particles
    var confetti = vec3<f32>(0.0);
    let p = in.uv * vec2<f32>(aspect, 1.0);
    for (var i = 0; i < 18; i = i + 1) {
        let fi = f32(i);
        let rnd = hash21(vec2<f32>(fi * 3.7, 11.3));
        let speed = 0.18 + 0.25 * rnd.y;
        let cx = fract(rnd.x + sin(u.time * 1.8 + fi) * 0.04) * aspect;
        let cy = fract(rnd.y + u.time * speed);
        let d = length(p - vec2<f32>(cx, cy));
        let dot_glow = smoothstep(0.014, 0.003, d);
        confetti = confetti + pal(rnd.x + u.time * 0.3) * dot_glow * 0.45;
    }

    // Cursor rainbow spotlight
    let dc = length((in.uv - u.cursor_pos) * vec2<f32>(aspect, 1.0));
    let spot = exp(-dc * 10.0) * (0.14 + 0.20 * u.keystroke_pulse + 0.28 * u.fx_pulse) * pal(u.time * 0.9);

    return vec4<f32>(base.rgb + big_top + confetti + spot, base.a);
}
