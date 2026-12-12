// Prism: STEEZY's own look. Text stays crisp and untouched; the logo's
// cyan -> periwinkle -> violet -> pink gradient lives in the light around
// it: a comet cursor that leaves a gradient trail, a prism ring on every
// keystroke, and a slow gradient sweep along the window's edges.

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

// The STEEZY logo gradient, t in 0..1 (wraps).
fn steezy(t_in: f32) -> vec3<f32> {
    let t = fract(t_in) * 4.0;
    let c0 = vec3<f32>(0.36, 0.93, 1.00); // cyan
    let c1 = vec3<f32>(0.63, 0.71, 1.00); // periwinkle
    let c2 = vec3<f32>(0.76, 0.57, 0.98); // violet
    let c3 = vec3<f32>(1.00, 0.30, 0.62); // pink
    if (t < 1.0) { return mix(c0, c1, t); }
    if (t < 2.0) { return mix(c1, c2, t - 1.0); }
    if (t < 3.0) { return mix(c2, c3, t - 2.0); }
    return mix(c3, c0, t - 3.0);
}

// Distance from p to segment a-b, and how far along it (0 at a).
fn seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    let ab = b - a;
    let h = clamp(dot(p - a, ab) / max(dot(ab, ab), 1e-6), 0.0, 1.0);
    return vec2<f32>(length(p - a - ab * h), h);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let scene = textureSampleLevel(scene_tex, scene_sampler, in.uv, 0.0);
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let k = vec2<f32>(aspect, 1.0);
    let p = in.uv * k;
    let c = u.cursor_pos * k;
    var col = scene.rgb;
    let lum = dot(scene.rgb, vec3<f32>(0.299, 0.587, 0.114));
    // Light goes on the background, barely on text, so glyphs stay sharp.
    let bg = 1.0 - smoothstep(0.25, 0.6, lum);

    // Comet: a core at the cursor and a tail back along its motion,
    // running pink at the head to cyan at the end.
    let vel = u.cursor_vel * k;
    let speed = length(vel);
    let tail = c - vel * 0.12;
    let s = seg(p, c, tail);
    let width = 0.004 + 0.006 * (1.0 - s.y);
    let comet = exp(-s.x / width) * smoothstep(0.0, 0.15, speed) * (1.0 - s.y);
    col += steezy(0.75 - s.y * 0.75) * comet * 0.35 * bg;

    // Halo: a soft glow whose colour drifts slowly through the gradient.
    let dc = length(p - c);
    let hue = u.time * 0.05;
    col += steezy(hue) * exp(-dc * 18.0) * (0.05 + 0.10 * u.keystroke_pulse) * bg;

    // Prism ring: each keystroke sends out a thin ring, its colour
    // turning around it.
    let r = (1.0 - u.keystroke_pulse) * 0.09;
    let ring = exp(-abs(dc - r) * 260.0) * u.keystroke_pulse;
    let ang = atan2(p.y - c.y, p.x - c.x) / 6.2831853;
    col += steezy(ang + hue) * ring * 0.45 * bg;

    // Edges: a thin gradient line that slowly sweeps around the window.
    let px = 1.0 / max(u.resolution.y, 1.0);
    let edge = min(min(in.uv.x * aspect, (1.0 - in.uv.x) * aspect), min(in.uv.y, 1.0 - in.uv.y));
    let along = in.uv.x * 0.6 + in.uv.y * 0.4 - u.time * 0.03;
    col += steezy(along) * exp(-edge / (px * 3.0)) * 0.22;
    col += steezy(along) * exp(-edge * 40.0) * 0.025 * bg;

    // Feedback: pink for an error, cyan for success.
    col += vec3<f32>(1.00, 0.30, 0.62) * u.error_pulse * 0.08 * bg;
    col += vec3<f32>(0.36, 0.93, 1.00) * u.success_pulse * 0.06 * bg;

    return vec4<f32>(col, scene.a);
}
