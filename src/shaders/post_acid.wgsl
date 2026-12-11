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

fn palette(t: f32) -> vec3<f32> {
    return 0.5 + 0.5 * cos(6.28318 * (vec3<f32>(1.0, 1.0, 1.0) * t + vec3<f32>(0.0, 0.33, 0.67)));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let centered = in.uv - 0.5;
    let dist_center = length(centered * vec2<f32>(aspect, 1.0));

    // Liquid breathing warp (subtle in center so text stays readable, stronger at edges & on keystrokes)
    let wave_amp = (0.0014 + 0.0032 * u.keystroke_pulse + 0.004 * u.error_pulse + 0.006 * u.fx_pulse) * (0.4 + dist_center);
    let warp = vec2<f32>(
        sin(in.uv.y * 18.0 + u.time * 2.7) * cos(in.uv.x * 11.0 - u.time * 1.9),
        cos(in.uv.x * 16.0 - u.time * 2.3) * sin(in.uv.y * 13.0 + u.time * 2.1)
    ) * wave_amp;

    // Cursor shockwave ripple
    let d_cursor = length((in.uv - u.cursor_pos) * vec2<f32>(aspect, 1.0));
    let ripple = sin(d_cursor * 38.0 - u.time * 10.0) * exp(-d_cursor * 6.5) * (0.002 + 0.006 * u.keystroke_pulse);
    let dir_c = normalize(in.uv - u.cursor_pos + vec2<f32>(0.0001, 0.0001));
    let uv_base = clamp(in.uv + warp + dir_c * ripple, vec2<f32>(0.001), vec2<f32>(0.999));

    // Chromatic prism dispersion
    let ca = 0.0014 + 0.0028 * u.keystroke_pulse + 0.002 * length(u.cursor_vel);
    let angle = u.time * 1.1;
    let ca_vec = vec2<f32>(cos(angle), sin(angle)) * ca;

    let r = textureSample(scene_tex, scene_sampler, clamp(uv_base + ca_vec, vec2<f32>(0.0), vec2<f32>(1.0))).r;
    let g = textureSample(scene_tex, scene_sampler, uv_base).g;
    let b = textureSample(scene_tex, scene_sampler, clamp(uv_base - ca_vec, vec2<f32>(0.0), vec2<f32>(1.0))).b;
    let a = textureSample(scene_tex, scene_sampler, uv_base).a;
    var col = vec3<f32>(r, g, b);

    // Iridescent plasma halo around cursor & edges
    let plasma_t = d_cursor * 2.2 - u.time * 0.45 + sin(in.uv.x * 5.0 + u.time) * 0.25;
    let rainbow = palette(plasma_t);
    let cursor_halo = exp(-d_cursor * 9.5) * (0.14 + 0.18 * u.keystroke_pulse);
    let edge_aura = smoothstep(0.45, 1.15, dist_center) * (0.07 + 0.08 * u.keystroke_pulse);

    col = col + rainbow * (cursor_halo + edge_aura);

    // Subtle color-cycling boost on bright glyphs
    let lum = dot(col, vec3<f32>(0.2126, 0.7152, 0.0722));
    if (lum > 0.32) {
        col = mix(col, col * (0.85 + 0.5 * rainbow), 0.22);
    }

    return vec4<f32>(col, a);
}
