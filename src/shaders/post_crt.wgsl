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

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    var uv = crt_curve(in.uv);

    // Native in-CRT command effects (never un-warps the curved glass!)
    let fx = u.fx_pulse;
    let kind = u.fx_kind;
    if (fx > 0.005) {
        if (abs(kind - 3.0) < 0.2) {
            // cd / warp: smooth curved CRT tube zoom-pulse
            let zoom = 1.0 - 0.028 * sin(fx * 3.14159);
            uv = (uv - 0.5) * zoom + 0.5;
        } else if (abs(kind - 2.0) < 0.2) {
            // rm / destroy: analog CRT degauss wobble inside the tube
            let degauss = sin(uv.y * 28.0 + u.time * 38.0) * 0.007 * fx;
            uv.x = uv.x + degauss;
        }
    }

    // Subtle horizontal sync jitter on command error
    if (u.error_pulse > 0.01) {
        let sync_tear = sin(uv.y * 42.0 + u.time * 45.0) * 0.003 * u.error_pulse;
        uv.x = uv.x + sync_tear;
    }

    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) {
        return vec4<f32>(0.008, 0.008, 0.014, 1.0);
    }

    let bezel = rounded_bezel_mask(uv, u.resolution);
    if (bezel <= 0.001) {
        return vec4<f32>(0.008, 0.008, 0.014, 1.0);
    }

    let texel = 1.0 / max(u.resolution, vec2<f32>(1.0));

    // Subtle edge chromatic convergence error (spikes slightly during CRT degauss)
    let edge_r2 = dot(uv * 2.0 - 1.0, uv * 2.0 - 1.0);
    let degauss_ca = select(0.0, 0.0025 * fx, abs(kind - 2.0) < 0.2);
    let ca = (0.0005 + 0.0007 * edge_r2) * (1.0 + 1.4 * u.error_pulse) + degauss_ca;
    let r = textureSample(scene_tex, scene_sampler, clamp(uv + vec2<f32>(ca, 0.0), vec2<f32>(0.0), vec2<f32>(1.0))).r;
    let g = textureSample(scene_tex, scene_sampler, uv).g;
    let b = textureSample(scene_tex, scene_sampler, clamp(uv - vec2<f32>(ca, 0.0), vec2<f32>(0.0), vec2<f32>(1.0))).b;
    let a = textureSample(scene_tex, scene_sampler, uv).a;
    var col = vec3<f32>(r, g, b);

    // 2-ring Gaussian phosphor halation (bright glyphs glow softly into dark glass)
    var bloom = vec3<f32>(0.0);
    bloom = bloom + textureSample(scene_tex, scene_sampler, clamp(uv + vec2<f32>(texel.x * 2.0, 0.0), vec2<f32>(0.0), vec2<f32>(1.0))).rgb * 0.20;
    bloom = bloom + textureSample(scene_tex, scene_sampler, clamp(uv - vec2<f32>(texel.x * 2.0, 0.0), vec2<f32>(0.0), vec2<f32>(1.0))).rgb * 0.20;
    bloom = bloom + textureSample(scene_tex, scene_sampler, clamp(uv + vec2<f32>(texel.x * 4.5, 0.0), vec2<f32>(0.0), vec2<f32>(1.0))).rgb * 0.12;
    bloom = bloom + textureSample(scene_tex, scene_sampler, clamp(uv - vec2<f32>(texel.x * 4.5, 0.0), vec2<f32>(0.0), vec2<f32>(1.0))).rgb * 0.12;
    bloom = bloom + textureSample(scene_tex, scene_sampler, clamp(uv + vec2<f32>(0.0, texel.y * 2.2), vec2<f32>(0.0), vec2<f32>(1.0))).rgb * 0.14;
    bloom = bloom + textureSample(scene_tex, scene_sampler, clamp(uv - vec2<f32>(0.0, texel.y * 2.2), vec2<f32>(0.0), vec2<f32>(1.0))).rgb * 0.14;
    bloom = bloom + textureSample(scene_tex, scene_sampler, clamp(uv + vec2<f32>(texel.x * 2.5, texel.y * 2.5), vec2<f32>(0.0), vec2<f32>(1.0))).rgb * 0.08;
    bloom = bloom + textureSample(scene_tex, scene_sampler, clamp(uv - vec2<f32>(texel.x * 2.5, texel.y * 2.5), vec2<f32>(0.0), vec2<f32>(1.0))).rgb * 0.08;

    let bloom_lum = dot(bloom, vec3<f32>(0.2126, 0.7152, 0.0722));
    col = col + bloom * smoothstep(0.05, 0.65, bloom_lum) * (0.64 + 0.22 * u.keystroke_pulse + 0.35 * fx);

    // Soft phosphor glow around the cursor inside the curved tube
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let d_cur = length((uv - u.cursor_pos) * vec2<f32>(aspect, 1.0));
    col = col + vec3<f32>(0.35, 0.88, 1.0) * exp(-d_cur * 12.0) * (0.09 + 0.12 * u.keystroke_pulse);

    // Sony Trinitron RGB aperture-grille phosphor triads
    let px = uv.x * u.resolution.x;
    let triad = px - floor(px / 3.0) * 3.0;
    var grille = vec3<f32>(0.85, 0.85, 0.85);
    if (triad < 1.0) {
        grille = vec3<f32>(1.16, 0.84, 0.84);
    } else if (triad < 2.0) {
        grille = vec3<f32>(0.84, 1.16, 0.84);
    } else {
        grille = vec3<f32>(0.84, 0.84, 1.16);
    }

    // Slot-mask subtle horizontal phosphor cell break
    let py = uv.y * u.resolution.y;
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
        let scan_beam = exp(-abs(uv.y - (1.0 - fx)) * 18.0) * fx;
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

    // Subtle glass reflection & vignette
    let vig = 1.0 - 0.16 * edge_r2;
    let glass_glare = exp(-length(uv - vec2<f32>(0.25, 0.18)) * 4.5) * 0.018;
    let phosphor_floor = vec3<f32>(0.012, 0.015, 0.022);

    let final_rgb = (max(col, phosphor_floor) * scan * vig + fx_glow + glass_glare) * bezel;
    return vec4<f32>(final_rgb, a);
}
