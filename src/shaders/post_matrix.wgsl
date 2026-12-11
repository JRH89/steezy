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

fn hash21(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453123);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let base = textureSample(scene_tex, scene_sampler, in.uv);

    let cols = floor(u.resolution.x / 12.0);
    let col_id = floor(in.uv.x * cols);
    let col_x = fract(in.uv.x * cols);

    let speed = 0.25 + 0.45 * hash11(col_id + 3.1);
    let offset = hash11(col_id * 1.7 + 9.2) * 10.0;
    let y_pos = fract(in.uv.y + u.time * speed + offset);

    // Falling head + trailing tail
    let tail = pow(1.0 - y_pos, 6.0);
    let head = smoothstep(0.03, 0.0, y_pos) * 0.9;
    let cell_y = floor(in.uv.y * (u.resolution.y / 14.0) + u.time * speed * 12.0);
    let flicker = step(0.25, hash21(vec2<f32>(col_id, cell_y + floor(u.time * 6.0))));
    let lane_mask = smoothstep(0.15, 0.4, col_x) * smoothstep(0.85, 0.6, col_x);

    let rain = (tail * flicker + head) * lane_mask;
    var tint = vec3<f32>(0.12, 0.95, 0.42);
    if (abs(u.fx_kind - 2.0) < 0.2 && u.fx_pulse > 0.01) {
        tint = mix(tint, vec3<f32>(1.0, 0.2, 0.32), u.fx_pulse);
    }
    let rain_col = tint * rain * (0.14 + 0.16 * u.keystroke_pulse + 0.26 * u.fx_pulse)
        + vec3<f32>(0.7, 1.0, 0.85) * head * lane_mask * 0.12;

    return vec4<f32>(base.rgb + rain_col, base.a);
}
