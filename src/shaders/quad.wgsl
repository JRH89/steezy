struct ScreenUniform {
    resolution: vec2<f32>,
    _pad: vec2<f32>,
};

@group(0) @binding(0)
var<uniform> screen: ScreenUniform;

struct VertexInput {
    @location(0) pos: vec2<f32>, // unit quad 0..1
};

struct InstanceInput {
    @location(1) rect: vec4<f32>,  // x, y, w, h in pixels
    @location(2) color: vec4<f32>, // rgba
};

struct VertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_main(vert: VertexInput, inst: InstanceInput) -> VertexOutput {
    let px = inst.rect.xy + vert.pos * inst.rect.zw;
    let ndc_x = (px.x / screen.resolution.x) * 2.0 - 1.0;
    let ndc_y = 1.0 - (px.y / screen.resolution.y) * 2.0;

    var out: VertexOutput;
    out.clip_pos = vec4<f32>(ndc_x, ndc_y, 0.0, 1.0);
    out.color = inst.color;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return in.color;
}
