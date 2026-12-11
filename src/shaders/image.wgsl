struct ImageUniform {
    rect: vec4<f32>,       // x, y, w, h in pixels
    resolution: vec2<f32>, // screen w, h
    _pad: vec2<f32>,
};

@group(0) @binding(0) var<uniform> u: ImageUniform;
@group(0) @binding(1) var img_tex: texture_2d<f32>;
@group(0) @binding(2) var img_samp: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    var uv = vec2<f32>(0.0, 0.0);
    if (vid == 1u || vid == 3u) { uv = vec2<f32>(1.0, 0.0); }
    if (vid == 2u || vid == 5u) { uv = vec2<f32>(0.0, 1.0); }
    if (vid == 4u) { uv = vec2<f32>(1.0, 1.0); }

    let px = u.rect.xy + uv * u.rect.zw;
    let ndc_x = (px.x / u.resolution.x) * 2.0 - 1.0;
    let ndc_y = 1.0 - (px.y / u.resolution.y) * 2.0;

    var out: VsOut;
    out.pos = vec4<f32>(ndc_x, ndc_y, 0.0, 1.0);
    out.uv = uv;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return textureSample(img_tex, img_samp, in.uv);
}
