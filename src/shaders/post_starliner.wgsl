// Starliner: a luxury yacht between the stars. Silver and graphite, quiet
// until something happens. Text stays crisp; light lives in the dark.
//   cursor  : a cool silver glow; now and then it flares into a tiny quasar
//   mkdir   : a quasar ignites at the cursor (fx_kind 1)
//   rm      : a black hole swallows the space around the cursor (fx_kind 2)
//   cd      : a side-on jump: star streaks rush across, left to right (fx_kind 3)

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

const SILVER = vec3<f32>(0.80, 0.84, 0.90);
const WHITE = vec3<f32>(0.95, 0.97, 1.00);
const ICE = vec3<f32>(0.62, 0.78, 1.00);
const EMBER = vec3<f32>(1.00, 0.78, 0.55);

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

// One effect is "on" while fx_pulse fades from 1 to 0.
fn fx(kind: f32) -> f32 {
    return select(0.0, u.fx_pulse, abs(u.fx_kind - kind) < 0.2);
}

// A quasar at c: a white core, a soft halo and two thin jets along `axis`.
fn quasar(p: vec2<f32>, c: vec2<f32>, axis: vec2<f32>, size: f32) -> vec3<f32> {
    let d = p - c;
    let r = length(d);
    let along = dot(d, axis);
    let across = dot(d, vec2<f32>(-axis.y, axis.x));
    let core = exp(-r / (0.004 * size));
    let halo = exp(-r / (0.03 * size)) * 0.35;
    let jet = exp(-abs(across) / (0.0018 * size)) * exp(-abs(along) / (0.09 * size));
    return WHITE * core + ICE * halo + mix(ICE, WHITE, 0.5) * jet * 0.8;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let k = vec2<f32>(aspect, 1.0);
    let c = u.cursor_pos * k;

    // rm: a black hole at the cursor bends the screen in toward it.
    let bh = fx(2.0);
    var uv = in.uv;
    if (bh > 0.001) {
        let d = in.uv * k - c;
        let r = max(length(d), 1e-4);
        let pull = bh * 0.012 / (r + 0.02);
        uv = (in.uv * k - d / r * min(pull, r * 0.9)) / k;
    }

    // cd: a side-on jump smears the scene sideways.
    let warp = fx(3.0);
    var scene = textureSampleLevel(scene_tex, scene_sampler, uv, 0.0);
    if (warp > 0.001) {
        let blur = 0.006 * warp;
        var acc = scene.rgb;
        for (var i = 1; i <= 4; i = i + 1) {
            acc += textureSampleLevel(scene_tex, scene_sampler, uv - vec2<f32>(blur * f32(i), 0.0), 0.0).rgb;
        }
        scene = vec4<f32>(acc / 5.0, scene.a);
    }

    let p = uv * k;
    var col = scene.rgb;
    let lum = dot(scene.rgb, vec3<f32>(0.299, 0.587, 0.114));
    let bg = 1.0 - smoothstep(0.22, 0.55, lum);

    // Far stars, drifting slowly to the left as if we're under way.
    let star_uv = vec2<f32>(in.uv.x * aspect + u.time * 0.004, in.uv.y) * 140.0;
    let cell = floor(star_uv);
    let h = hash(cell);
    if (h > 0.985) {
        let sp = fract(star_uv) - vec2<f32>(hash(cell + 3.1), hash(cell + 7.7));
        let twinkle = 0.6 + 0.4 * sin(u.time * (1.0 + h * 3.0) + h * 40.0);
        col += SILVER * exp(-length(sp) * 9.0) * 0.12 * twinkle * bg;
    }

    // Cursor: a cool silver glow that brightens as you type.
    let dc = length(p - c);
    col += SILVER * exp(-dc * 20.0) * (0.05 + 0.08 * u.keystroke_pulse) * bg;

    // Now and then the cursor flares into a tiny quasar for a moment.
    let period = 11.0;
    let ph = fract(u.time / period);
    let flare = smoothstep(0.0, 0.02, ph) * (1.0 - smoothstep(0.02, 0.09, ph));
    if (flare > 0.001) {
        let a = floor(u.time / period) * 2.4;
        col += quasar(p, c, vec2<f32>(cos(a), sin(a)), 0.6) * flare * 0.35 * bg;
    }

    // mkdir: a quasar ignites, jets flung wide, then settles.
    let q = fx(1.0);
    if (q > 0.001) {
        let grow = 1.0 + (1.0 - q) * 2.5;
        let a = 0.6 + u.time * 0.4;
        col += quasar(p, c, vec2<f32>(cos(a), sin(a)), grow) * q * 0.6 * bg;
        // A thin shock ring running outward.
        let ring_r = (1.0 - q) * 0.25;
        col += ICE * exp(-abs(dc - ring_r) * 180.0) * q * 0.3;
    }

    // rm: the black hole itself: a dark core, a silver photon ring and a
    // warm accretion glow just outside it.
    if (bh > 0.001) {
        let rs = 0.035 * bh;
        col *= mix(1.0, smoothstep(rs * 0.6, rs * 1.4, dc), bh);
        let ring = exp(-abs(dc - rs * 1.5) * 300.0);
        col += mix(WHITE, EMBER, 0.35) * ring * bh * 0.7;
        let ang = atan2(p.y - c.y, p.x - c.x);
        let disk = exp(-abs(dc - rs * 2.4) * 90.0) * (0.6 + 0.4 * sin(ang * 3.0 + u.time * 6.0));
        col += EMBER * disk * bh * 0.25;
    }

    // cd: star streaks racing across the screen, left to right.
    if (warp > 0.001) {
        let rows = 90.0;
        let row = floor(in.uv.y * rows);
        let rh = hash(vec2<f32>(row, 1.0));
        if (rh > 0.6) {
            let speed = 1.5 + rh * 2.5;
            let x = fract(in.uv.x * 0.5 - u.time * speed * 0.25 + rh * 13.0);
            let streak = smoothstep(0.0, 0.25, x) * (1.0 - smoothstep(0.25, 0.27, x));
            let thin = 1.0 - smoothstep(0.0, 0.35, abs(fract(in.uv.y * rows) - 0.5));
            col += mix(SILVER, ICE, rh) * streak * thin * warp * 0.5 * bg;
        }
    }

    // A hairline of light along the top edge, like polished trim.
    let px = 1.0 / max(u.resolution.y, 1.0);
    col += SILVER * exp(-in.uv.y / (px * 2.0)) * 0.12;
    // A soft vignette to keep the eye in the middle.
    let v = length((in.uv - 0.5) * vec2<f32>(1.0, 0.8));
    col *= 1.0 - smoothstep(0.55, 1.0, v) * 0.18;

    col += vec3<f32>(0.95, 0.45, 0.50) * u.error_pulse * 0.05 * bg;
    col += ICE * u.success_pulse * 0.04 * bg;

    return vec4<f32>(col, scene.a);
}
