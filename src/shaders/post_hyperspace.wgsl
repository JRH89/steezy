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

fn hash12(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 = p3 + dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn star_layer(angle: f32, log_r: f32, t: f32, density: f32, seed: f32) -> f32 {
    let seg_a = floor(angle * density);
    let frac_a = fract(angle * density) - 0.5;
    let rnd = hash12(vec2<f32>(seg_a, seed));
    if (rnd < 0.72) {
        return 0.0;
    }

    let speed = 1.6 + rnd * 2.2;
    let z = fract(log_r * 0.42 - t * speed + rnd * 10.0);
    // Elongated light-speed streak
    let streak_len = 0.22 + 0.18 * u.keystroke_pulse;
    let radial = smoothstep(0.0, 0.04, z) * smoothstep(streak_len, 0.04, z);
    let width = smoothstep(0.24, 0.0, abs(frac_a));
    return radial * width * (0.55 + 0.45 * rnd);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - 0.5) * vec2<f32>(aspect, 1.0);
    let r = max(length(p), 0.002);
    let angle = atan2(p.y, p.x) / 6.28318 + 0.5;
    let log_r = log(r);

    // Subtle radial warp surge on keystrokes
    let dir = p / r;
    let surge = (0.001 + 0.004 * u.keystroke_pulse + 0.012 * u.fx_pulse) * smoothstep(0.15, 0.85, r);
    let sample_uv = clamp(in.uv - dir * surge, vec2<f32>(0.0), vec2<f32>(1.0));
    let base = textureSample(scene_tex, scene_sampler, sample_uv);

    let warp_t = u.time * (1.0 + 0.35 * u.keystroke_pulse + 1.4 * u.fx_pulse);
    let s1 = star_layer(angle, log_r, warp_t, 54.0, 1.0);
    let s2 = star_layer(angle, log_r * 1.3, warp_t * 1.25, 88.0, 7.0);
    let s3 = star_layer(angle, log_r * 0.8, warp_t * 0.85, 34.0, 19.0);

    // Fade stars near very center so prompt stays super clean
    let center_fade = smoothstep(0.05, 0.38, r);
    let star_col = vec3<f32>(0.45, 0.88, 1.0) * s1
        + vec3<f32>(0.85, 0.94, 1.0) * s2
        + vec3<f32>(0.68, 0.45, 1.0) * s3;

    // Warp tunnel blue-violet edge glow
    let tunnel = smoothstep(0.45, 1.15, r) * (0.08 + 0.12 * u.keystroke_pulse);
    let tunnel_col = vec3<f32>(0.18, 0.55, 1.0) * tunnel;

    let final_rgb = base.rgb + star_col * center_fade * (0.55 + 0.45 * u.keystroke_pulse) + tunnel_col;
    return vec4<f32>(final_rgb, base.a);
}
