// Chroma Split: red/cyan channel separation, like a misconverged CRT or the
// TikTok-logo / anaglyph 3D look. The split grows toward the screen edges
// (lens-style), breathes slowly, kicks on keystrokes and blows out on errors.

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

fn hash11(p: f32) -> f32 {
    return fract(sin(p * 127.1) * 43758.5453123);
}

fn samp(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(scene_tex, scene_sampler, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let px = 1.0 / max(u.resolution, vec2<f32>(1.0));

    // Split direction: mostly horizontal, with a slow diagonal drift.
    let ang = 0.35 * sin(u.time * 0.4);
    let dir = vec2<f32>(cos(ang), sin(ang));

    // Lens-style: barely split in the middle, wider at the edges.
    let centered = in.uv - vec2<f32>(0.5);
    let edge = dot(centered, centered) * 4.0;

    // Size in pixels: a calm base, breathing, plus keystroke / error kicks.
    let breathe = 0.5 + 0.5 * sin(u.time * 1.3);
    var amount = 0.6 + 0.3 * breathe + 1.0 * edge
        + 1.2 * u.keystroke_pulse
        + 5.0 * u.error_pulse
        + 1.0 * u.fx_pulse;

    // Occasional horizontal "tracking" tear in a thin band, like a bad signal.
    let t_step = floor(u.time * 8.0);
    let band = floor(in.uv.y * 40.0);
    let tear = step(0.997 - 0.05 * u.error_pulse, hash11(band + t_step * 13.7));
    amount = amount + 1.5 * tear;
    let tear_shift = (hash11(band * 2.3 + t_step) - 0.5) * 0.003 * tear;

    let uv = vec2<f32>(in.uv.x + tear_shift, in.uv.y);
    let off = dir * amount * px;

    let base = samp(uv);
    let red = samp(uv + off);
    let cyan = samp(uv - off);

    // Red channel from one side, green + blue (cyan) from the other.
    var col = vec3<f32>(red.r, cyan.g, cyan.b);

    // Keep the fringes from dimming the text where the channels overlap.
    col = max(col, base.rgb * 0.85);

    // Faint scanlines and vignette for the retro-screen feel.
    let scan = 0.95 + 0.05 * sin(in.uv.y * u.resolution.y * 3.14159);
    let vig = 1.0 - 0.25 * edge;

    return vec4<f32>(col * scan * vig, base.a);
}
