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
    let texel = 2.0 / max(u.resolution, vec2<f32>(1.0));

    var bloom = vec3<f32>(0.0);
    let offsets = array<vec2<f32>, 8>(
        vec2<f32>( 1.0,  0.0), vec2<f32>(-1.0,  0.0),
        vec2<f32>( 0.0,  1.0), vec2<f32>( 0.0, -1.0),
        vec2<f32>( 1.5,  1.5), vec2<f32>(-1.5,  1.5),
        vec2<f32>( 1.5, -1.5), vec2<f32>(-1.5, -1.5)
    );
    for (var i = 0; i < 8; i = i + 1) {
        let s = textureSample(scene_tex, scene_sampler, in.uv + offsets[i] * texel).rgb;
        let lum = dot(s, vec3<f32>(0.2126, 0.7152, 0.0722));
        if (lum > 0.35) {
            bloom = bloom + s * (lum - 0.35);
        }
    }
    bloom = bloom * (0.14 + 0.08 * u.keystroke_pulse);

    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let d = length((in.uv - u.cursor_pos) * vec2<f32>(aspect, 1.0));
    let aura = exp(-d * 14.0) * 0.09 * vec3<f32>(0.45, 0.85, 1.0);

    return vec4<f32>(base.rgb + bloom + aura, base.a);
}
