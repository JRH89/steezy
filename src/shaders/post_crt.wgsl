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

fn crt_curve(uv: vec2<f32>) -> vec2<f32> {
    let c = uv * 2.0 - 1.0;
    let offset = c.yx / vec2<f32>(5.2, 4.6);
    let warped = c + c * offset * offset;
    return warped * 0.5 + 0.5;
}

fn rounded_bezel_mask(uv: vec2<f32>, res: vec2<f32>) -> f32 {
    let aspect = res.x / max(res.y, 1.0);
    let p = abs(uv - 0.5) * vec2<f32>(aspect, 1.0);
    let half_ext = vec2<f32>(0.5 * aspect, 0.5) - vec2<f32>(0.028);
    let d = length(max(p - half_ext, vec2<f32>(0.0))) - 0.028;
    return 1.0 - smoothstep(-0.004, 0.004, d);
}

// Bright-pass extract from phosphor_glow.txt: sqrt pre-boosts thin glyph strokes.
fn bright_pass(uv: vec2<f32>, threshold: f32) -> vec3<f32> {
    let c = textureSampleLevel(scene_tex, scene_sampler, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb;
    let lum = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    let bright = sqrt(max(0.0, lum - threshold));
    return c * bright;
}

// 9-tap Gaussian phosphor blur (weights from phosphor_glow.txt).
fn gaussian_phosphor(uv: vec2<f32>, step_uv: vec2<f32>, threshold: f32) -> vec3<f32> {
    var w = array<f32, 5>(0.227027, 0.1945946, 0.1216216, 0.054054, 0.016216);
    var res = bright_pass(uv, threshold) * w[0];
    for (var i = 1; i < 5; i = i + 1) {
        let fi = f32(i);
        let off_h = vec2<f32>(step_uv.x * fi, 0.0);
        let off_v = vec2<f32>(0.0, step_uv.y * fi);
        let wt = w[i] * 0.5;
        res = res + (bright_pass(uv + off_h, threshold) + bright_pass(uv - off_h, threshold)) * wt;
        res = res + (bright_pass(uv + off_v, threshold) + bright_pass(uv - off_v, threshold)) * wt;
    }
    return res;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    var uv = crt_curve(in.uv);

    // Native in-CRT command effects (never un-warps the curved glass)
    let fx = u.fx_pulse;
    let kind = u.fx_kind;
    if (fx > 0.005) {
        if (abs(kind - 3.0) < 0.2) {
            let zoom = 1.0 - 0.028 * sin(fx * 3.14159);
            uv = (uv - 0.5) * zoom + 0.5;
        } else if (abs(kind - 2.0) < 0.2) {
            let degauss = sin(uv.y * 28.0 + u.time * 38.0) * 0.007 * fx;
            uv.x = uv.x + degauss;
        }
    }

    if (u.error_pulse > 0.01) {
        let sync_tear = sin(uv.y * 42.0 + u.time * 45.0) * 0.003 * u.error_pulse;
        uv.x = uv.x + sync_tear;
    }

    let in_bounds = step(0.0, uv.x) * step(uv.x, 1.0) * step(0.0, uv.y) * step(uv.y, 1.0);
    let bezel = rounded_bezel_mask(uv, u.resolution) * in_bounds;
    let cuv = clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0));
    let texel = 1.0 / max(u.resolution, vec2<f32>(1.0));

    // Edge chromatic convergence error
    let edge_r2 = dot(cuv * 2.0 - 1.0, cuv * 2.0 - 1.0);
    let degauss_ca = select(0.0, 0.0025 * fx, abs(kind - 2.0) < 0.2);
    let ca = (0.0005 + 0.0007 * edge_r2) * (1.0 + 1.4 * u.error_pulse) + degauss_ca;
    let r = textureSampleLevel(scene_tex, scene_sampler, clamp(cuv + vec2<f32>(ca, 0.0), vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).r;
    let g = textureSampleLevel(scene_tex, scene_sampler, cuv, 0.0).g;
    let b = textureSampleLevel(scene_tex, scene_sampler, clamp(cuv - vec2<f32>(ca, 0.0), vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).b;
    let a = textureSampleLevel(scene_tex, scene_sampler, cuv, 0.0).a;
    var col = vec3<f32>(r, g, b);

    // Dual-radius phosphor glow (from phosphor_glow.txt):
    // tight near pass keeps glyph edges legible, wide far pass adds ambient CRT haze.
    let glow_threshold = 0.08;
    let glow_near = gaussian_phosphor(cuv, texel * 1.25, glow_threshold);
    let glow_far  = gaussian_phosphor(cuv, texel * 3.8, glow_threshold);
    let near_intensity = 0.48 + 0.18 * u.keystroke_pulse + 0.25 * fx;
    let far_intensity  = 0.28 + 0.12 * u.keystroke_pulse + 0.20 * fx;
    col = col + glow_near * near_intensity + glow_far * far_intensity;

    // Sony Trinitron RGB aperture-grille phosphor triads
    let px = cuv.x * u.resolution.x;
    let triad = px - floor(px / 3.0) * 3.0;
    var grille = vec3<f32>(0.85, 0.85, 0.85);
    if (triad < 1.0) {
        grille = vec3<f32>(1.16, 0.84, 0.84);
    } else if (triad < 2.0) {
        grille = vec3<f32>(0.84, 1.16, 0.84);
    } else {
        grille = vec3<f32>(0.84, 0.84, 1.16);
    }

    let py = cuv.y * u.resolution.y;
    let slot = 0.94 + 0.06 * sin(py * 2.094 + floor(px / 3.0) * 1.57);
    col = col * grille * slot;

    // Beam-width modulated scanlines
    let lum = dot(col, vec3<f32>(0.2126, 0.7152, 0.0722));
    let scan_depth = mix(0.16, 0.06, clamp(lum * 1.6, 0.0, 1.0));
    let scan = (1.0 - scan_depth) + scan_depth * sin(py * 3.14159);

    // Native CRT phosphor command wave inside the curved tube
    var fx_glow = vec3<f32>(0.0);
    if (fx > 0.005) {
        let wave_r = 1.0 - fx;
        let ring = exp(-abs(sqrt(edge_r2) - wave_r * 1.2) * 9.0) * fx;
        let scan_beam = exp(-abs(cuv.y - (1.0 - fx)) * 18.0) * fx;
        if (abs(kind - 1.0) < 0.2) {
            fx_glow = vec3<f32>(0.2, 0.95, 0.55) * (ring * 0.25 + scan_beam * 0.14);
        } else if (abs(kind - 2.0) < 0.2) {
            fx_glow = vec3<f32>(1.0, 0.18, 0.32) * (ring * 0.28 + scan_beam * 0.18);
        } else if (abs(kind - 3.0) < 0.2) {
            fx_glow = vec3<f32>(0.25, 0.88, 1.0) * (ring * 0.24);
        } else if (abs(kind - 4.0) < 0.2) {
            fx_glow = vec3<f32>(1.0, 0.82, 0.25) * (ring * 0.26 + scan_beam * 0.16);
        } else if (abs(kind - 5.0) < 0.2) {
            fx_glow = vec3<f32>(1.0, 0.45, 0.12) * (ring * 0.24);
        } else {
            fx_glow = vec3<f32>(0.18, 0.92, 0.65) * (ring * 0.22);
        }
    }

    let vig = 1.0 - 0.16 * edge_r2;
    let glass_glare = exp(-length(cuv - vec2<f32>(0.25, 0.18)) * 4.5) * 0.018;
    let phosphor_floor = vec3<f32>(0.012, 0.015, 0.022);

    let bezel_bg = vec3<f32>(0.008, 0.008, 0.014);
    let inner_rgb = max(col, phosphor_floor) * scan * vig + fx_glow + glass_glare;
    let final_rgb = mix(bezel_bg, inner_rgb, bezel);
    return vec4<f32>(final_rgb, a);
}
