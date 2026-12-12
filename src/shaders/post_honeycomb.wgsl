// Honeycomb: the Hivemind look. A hex grid over the screen whose cells light
// up amber at random and pulse, a honey shimmer sweeping across, cells glowing
// around the cursor, more cells waking on keystrokes and an amber flash on
// errors. Kept behind text: glow fades where the screen is bright.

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

fn hash21(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(123.34, 456.21));
    let r = q + dot(q, q + 45.32);
    return fract(r.x * r.y);
}

fn modv(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return a - b * floor(a / b);
}

// Local position within the nearest hex cell (xy) and the cell's id (zw).
fn hex_cell(p: vec2<f32>) -> vec4<f32> {
    let r = vec2<f32>(1.0, 1.7320508);
    let h = r * 0.5;
    let a = modv(p, r) - h;
    let b = modv(p - h, r) - h;
    var gv = b;
    if (dot(a, a) < dot(b, b)) {
        gv = a;
    }
    return vec4<f32>(gv, p - gv);
}

// 0 at the cell centre, 0.5 at its edge.
fn hex_dist(gv: vec2<f32>) -> f32 {
    let q = abs(gv);
    return max(dot(q, normalize(vec2<f32>(1.0, 1.7320508))), q.x);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let scene = textureSampleLevel(scene_tex, scene_sampler, in.uv, 0.0);
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);

    // About 34px per cell, whatever the window size.
    let cells_y = u.resolution.y / 34.0;
    let p = vec2<f32>(in.uv.x * aspect, in.uv.y) * cells_y;
    let hc = hex_cell(p);
    let d = hex_dist(hc.xy);
    let id = hc.zw;

    // Thin cell walls.
    let wall = smoothstep(0.43, 0.5, d);

    // Cells light up on a beat; keystrokes wake more of them.
    let beat = floor(u.time * 1.6);
    let rnd = hash21(id + beat * 0.37);
    let threshold = 0.9 - 0.25 * u.keystroke_pulse - 0.3 * u.success_pulse;
    let lit = step(threshold, rnd);
    let phase = fract(u.time * 1.6);
    let pulse = lit * sin(phase * 3.14159);
    let fill = (1.0 - smoothstep(0.0, 0.48, d)) * pulse;

    // Honey shimmer sweeping diagonally across the grid.
    let sweep = in.uv.x * aspect + in.uv.y - u.time * 0.35;
    let shimmer = pow(0.5 + 0.5 * sin(sweep * 3.0), 12.0);

    // Glow around the cursor.
    let dc = length((in.uv - u.cursor_pos) * vec2<f32>(aspect, 1.0));
    let near = exp(-dc * 9.0);

    let honey = vec3<f32>(1.0, 0.72, 0.16);
    let amber = vec3<f32>(1.0, 0.45, 0.05);

    // Keep the glow behind text: fade it where the scene is bright.
    let lum = dot(scene.rgb, vec3<f32>(0.299, 0.587, 0.114));
    let behind = 1.0 - smoothstep(0.18, 0.55, lum);

    var glow = vec3<f32>(0.0);
    glow += honey * wall * (0.05 + 0.12 * shimmer + 0.25 * near);
    glow += mix(amber, honey, 0.5 + 0.5 * sin(u.time + id.x)) * fill * 0.18;
    glow += honey * near * 0.05;
    glow += amber * u.error_pulse * (0.25 * wall + 0.12);

    // Warm honey tint and a soft vignette.
    let tinted = mix(scene.rgb, scene.rgb * vec3<f32>(1.06, 0.98, 0.86), 0.5);
    let vc = in.uv - vec2<f32>(0.5);
    let vig = 1.0 - 0.3 * dot(vc, vc) * 2.0;

    return vec4<f32>((tinted + glow * behind) * vig, scene.a);
}
