struct Uniforms {
    resolution: vec2<f32>,
    time: f32,
    dt: f32,
    cursor_pos: vec2<f32>,
    cursor_vel: vec2<f32>,
    keystroke_pulse: f32,
    error_pulse: f32,
    success_pulse: f32,
    _pad: f32,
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
    // Gentle barrel curvature
    let centered = in.uv * 2.0 - 1.0;
    let r2 = dot(centered, centered);
    let curved_uv = centered * (1.0 + 0.025 * r2) * 0.5 + 0.5;

    if (curved_uv.x < 0.0 || curved_uv.x > 1.0 || curved_uv.y < 0.0 || curved_uv.y > 1.0) {
        return vec4<f32>(0.015, 0.015, 0.025, 1.0);
    }

    let texel = 1.0 / max(u.resolution, vec2<f32>(1.0));

    // Chromatic aberration
    let ca = 0.0009 * (1.0 + 1.5 * u.error_pulse);
    let r = textureSample(scene_tex, scene_sampler, curved_uv + vec2<f32>(ca, 0.0)).r;
    let g = textureSample(scene_tex, scene_sampler, curved_uv).g;
    let b = textureSample(scene_tex, scene_sampler, curved_uv - vec2<f32>(ca, 0.0)).b;
    let a = textureSample(scene_tex, scene_sampler, curved_uv).a;
    var col = vec3<f32>(r, g, b);

    // Horizontal phosphor halation / bloom on bright pixels
    let p_left = textureSample(scene_tex, scene_sampler, curved_uv - vec2<f32>(texel.x * 2.0, 0.0)).rgb;
    let p_right = textureSample(scene_tex, scene_sampler, curved_uv + vec2<f32>(texel.x * 2.0, 0.0)).rgb;
    let p_up = textureSample(scene_tex, scene_sampler, curved_uv - vec2<f32>(0.0, texel.y * 1.5)).rgb;
    let p_down = textureSample(scene_tex, scene_sampler, curved_uv + vec2<f32>(0.0, texel.y * 1.5)).rgb;
    let halo = (p_left + p_right) * 0.28 + (p_up + p_down) * 0.14;
    let halo_lum = dot(halo, vec3<f32>(0.2126, 0.7152, 0.0722));
    col = col + halo * smoothstep(0.12, 0.75, halo_lum) * (0.36 + 0.14 * u.keystroke_pulse);

    // RGB aperture-grille phosphor subpixel triad mask
    let px = curved_uv.x * u.resolution.x;
    let triad = px - floor(px / 3.0) * 3.0;
    var mask = vec3<f32>(0.84, 0.84, 0.84);
    if (triad < 1.0) {
        mask = vec3<f32>(1.14, 0.82, 0.82);
    } else if (triad < 2.0) {
        mask = vec3<f32>(0.82, 1.14, 0.82);
    } else {
        mask = vec3<f32>(0.82, 0.82, 1.14);
    }
    col = col * mask;

    // Scanlines & shadow-mask vignette
    let scan = 0.88 + 0.12 * sin(curved_uv.y * u.resolution.y * 3.14159);
    let vig = 1.0 - 0.20 * r2;

    return vec4<f32>(col * scan * vig, a);
}
