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
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let delta = (in.uv - u.cursor_pos) * vec2<f32>(aspect, 1.0);
    let d = length(delta);
    let angle = atan2(delta.y, delta.x);

    // Subtle gravitational swirl around cursor on keystrokes
    let swirl = exp(-d * 7.0) * (0.04 + 0.14 * u.keystroke_pulse + 0.22 * u.fx_pulse);
    let rot = angle + swirl;
    let warped = u.cursor_pos + vec2<f32>(cos(rot) * d / aspect, sin(rot) * d);
    let base = textureSample(scene_tex, scene_sampler, clamp(warped, vec2<f32>(0.0), vec2<f32>(1.0)));

    // Spinning accretion spiral arms
    let spiral = sin(angle * 4.0 - d * 24.0 + u.time * 4.5);
    let ring = exp(-abs(d - 0.14) * 18.0) + max(spiral, 0.0) * exp(-d * 6.5) * 0.6;
    let ring_col = mix(vec3<f32>(0.35, 0.85, 1.0), vec3<f32>(0.95, 0.3, 0.85), 0.5 + 0.5 * sin(u.time * 2.0 + angle));

    return vec4<f32>(base.rgb + ring_col * ring * (0.12 + 0.14 * u.keystroke_pulse), base.a);
}
