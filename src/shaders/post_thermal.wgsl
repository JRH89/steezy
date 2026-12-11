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

fn thermal_ramp(t: f32) -> vec3<f32> {
    let x = clamp(t, 0.0, 1.0);
    if (x < 0.33) {
        return mix(vec3<f32>(0.05, 0.04, 0.22), vec3<f32>(0.55, 0.08, 0.65), x / 0.33);
    } else if (x < 0.66) {
        return mix(vec3<f32>(0.55, 0.08, 0.65), vec3<f32>(1.0, 0.35, 0.05), (x - 0.33) / 0.33);
    }
    return mix(vec3<f32>(1.0, 0.35, 0.05), vec3<f32>(1.0, 0.98, 0.65), (x - 0.66) / 0.34);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let base = textureSample(scene_tex, scene_sampler, in.uv);
    let lum = dot(base.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));

    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let d = length((in.uv - u.cursor_pos) * vec2<f32>(aspect, 1.0));
    let heat = clamp(lum * 1.15 + exp(-d * 10.0) * (0.28 + 0.25 * u.keystroke_pulse), 0.0, 1.0);

    let therm = thermal_ramp(heat);
    let blended = mix(base.rgb, therm, 0.55);
    return vec4<f32>(blended, base.a);
}
