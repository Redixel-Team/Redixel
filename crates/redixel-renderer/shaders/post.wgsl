// Redixel — Full-Screen Passes
//
// One triangle covering the whole viewport, generated from `vertex_index`, so
// these passes bind no vertex buffer. What hangs outside the viewport is
// clipped.
@group(0) @binding(0)
var source: texture_2d<f32>;

@group(0) @binding(1)
var source_sampler: sampler;

struct VertexOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_screen(@builtin(vertex_index) index: u32) -> VertexOut {
    let uv: vec2<f32> = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));

    var out: VertexOut;
    out.clip_pos = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    out.uv = uv;
    return out;
}

@fragment
fn fs_copy(in: VertexOut) -> @location(0) vec4<f32> {
    return textureSample(source, source_sampler, in.uv);
}
