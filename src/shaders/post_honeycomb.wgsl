// Hivemind: the welcome splash's colours as a shader. Text takes a slow
// diagonal cyan -> mint -> honey -> amber gradient with a soft shimmer;
// backgrounds are left alone.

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

// Splash colours, cycling cyan -> mint -> honey -> amber -> back.
fn hive_gradient(t: f32) -> vec3<f32> {
    let cyan = vec3<f32>(0.36, 0.93, 1.0);
    let mint = vec3<f32>(0.55, 0.90, 0.68);
    let honey = vec3<f32>(1.0, 0.78, 0.18);
    let amber = vec3<f32>(1.0, 0.52, 0.10);
    let x = fract(t) * 4.0;
    if (x < 1.0) { return mix(cyan, mint, x); }
    if (x < 2.0) { return mix(mint, honey, x - 1.0); }
    if (x < 3.0) { return mix(honey, amber, x - 2.0); }
    return mix(amber, cyan, x - 3.0);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let scene = textureSampleLevel(scene_tex, scene_sampler, in.uv, 0.0);
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);

    // Diagonal band drifting slowly, like the splash's HIVEMIND art.
    let diag = in.uv.x * aspect * 0.35 + in.uv.y * 0.25;
    let grad = hive_gradient(diag - u.time * 0.04);

    // Recolour text (bright pixels), keeping its brightness so it stays readable.
    let lum = dot(scene.rgb, vec3<f32>(0.299, 0.587, 0.114));
    let text = smoothstep(0.22, 0.55, lum);
    let grad_lum = dot(grad, vec3<f32>(0.299, 0.587, 0.114));
    let painted = grad * (lum / max(grad_lum, 0.05)) * 1.08;
    var col = mix(scene.rgb, min(painted, vec3<f32>(1.0)), text * 0.85);

    // A soft shimmer sweeping across the text.
    let sweep = pow(0.5 + 0.5 * sin((diag * 6.0 - u.time * 0.9)), 24.0);
    col += grad * sweep * text * 0.25;

    // Cursor glow and reactions in the same colours.
    let dc = length((in.uv - u.cursor_pos) * vec2<f32>(aspect, 1.0));
    col += grad * exp(-dc * 16.0) * (0.04 + 0.08 * u.keystroke_pulse);
    col += vec3<f32>(1.0, 0.52, 0.10) * u.error_pulse * 0.10 * (1.0 - text);
    col += vec3<f32>(0.55, 0.90, 0.68) * u.success_pulse * 0.06 * (1.0 - text);

    return vec4<f32>(col, scene.a);
}
