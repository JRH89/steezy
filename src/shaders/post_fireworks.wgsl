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
    let base = textureSample(scene_tex, scene_sampler, in.uv);
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = in.uv * vec2<f32>(aspect, 1.0);

    var sparks = vec3<f32>(0.0);
    // 3 repeating firework bursts
    for (var b = 0; b < 3; b = b + 1) {
        let fb = f32(b);
        let t_local = fract(u.time * 0.45 + fb * 0.33);
        let cycle = floor(u.time * 0.45 + fb * 0.33);
        let center_rnd = hash21(vec2<f32>(cycle + fb * 13.7, fb * 5.1));
        let center = vec2<f32>(0.2 + 0.6 * center_rnd.x, 0.18 + 0.55 * center_rnd.y) * vec2<f32>(aspect, 1.0);
        let burst_col = pal(center_rnd.x + fb * 0.27);

        for (var i = 0; i < 14; i = i + 1) {
            let fi = f32(i);
            let dir_rnd = hash21(vec2<f32>(fi + fb * 31.0, cycle));
            let ang = dir_rnd.x * 6.28318;
            let spd = 0.14 + 0.28 * dir_rnd.y;
            let pos = center + vec2<f32>(cos(ang), sin(ang)) * spd * t_local + vec2<f32>(0.0, 0.18 * t_local * t_local);
            let d = length(p - pos);
            let fade = (1.0 - t_local) * smoothstep(0.0, 0.08, t_local);
            sparks = sparks + burst_col * (0.0005 / (d * d + 0.0004)) * fade * 0.16;
        }
    }

    // Cursor spark burst on keystrokes
    let dc = length((in.uv - u.cursor_pos) * vec2<f32>(aspect, 1.0));
    let cursor_flash = exp(-dc * 18.0) * u.keystroke_pulse * 0.35 * pal(u.time * 0.8);

    return vec4<f32>(base.rgb + sparks + cursor_flash, base.a);
}
