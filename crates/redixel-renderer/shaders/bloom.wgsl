// Redixel — Bloom Passes
//
// Appended to `post.wgsl`, whose vertex stage and `source` binding it uses.
//
// The bright parts of the scene are shrunk by half, level after level, then
// each level is blurred back up and added to the one above. The first carries
// the sum of them all, which is finally added to the scene.
struct BloomParams {
    threshold: f32,
    intensity: f32,
    _padding: vec2<f32>,
}

@group(1) @binding(0)
var<uniform> params: BloomParams;

fn tap(uv: vec2<f32>) -> vec3<f32> {
    return textureSample(source, source_sampler, uv).rgb;
}

// Scales `color` down by how far its brightest channel is above the threshold,
// which keeps its hue.
fn above_threshold(color: vec3<f32>) -> vec3<f32> {
    let peak: f32 = max(color.r, max(color.g, color.b));
    return color * max(peak - params.threshold, 0.0) / max(peak, 0.0001);
}

// The scene to the first level. Each sample is cut before averaging, so that
// specks smaller than a pixel of the level still glow.
@fragment
fn fs_bright(in: VertexOut) -> @location(0) vec4<f32> {
    let texel: vec2<f32> = 1.0 / vec2<f32>(textureDimensions(source));
    var sum: vec3<f32> = above_threshold(tap(in.uv)) * 4.0;
    sum += above_threshold(tap(in.uv + texel * vec2<f32>(-1.0, -1.0)));
    sum += above_threshold(tap(in.uv + texel * vec2<f32>(1.0, -1.0)));
    sum += above_threshold(tap(in.uv + texel * vec2<f32>(-1.0, 1.0)));
    sum += above_threshold(tap(in.uv + texel * vec2<f32>(1.0, 1.0)));
    return vec4<f32>(sum / 8.0, 1.0);
}

// One level to the next, half its size.
@fragment
fn fs_down(in: VertexOut) -> @location(0) vec4<f32> {
    let texel: vec2<f32> = 1.0 / vec2<f32>(textureDimensions(source));
    var sum: vec3<f32> = tap(in.uv) * 4.0;
    sum += tap(in.uv + texel * vec2<f32>(-1.0, -1.0));
    sum += tap(in.uv + texel * vec2<f32>(1.0, -1.0));
    sum += tap(in.uv + texel * vec2<f32>(-1.0, 1.0));
    sum += tap(in.uv + texel * vec2<f32>(1.0, 1.0));
    return vec4<f32>(sum / 8.0, 1.0);
}

// A smooth enlargement of `source`.
fn enlarged(uv: vec2<f32>) -> vec3<f32> {
    let texel: vec2<f32> = 1.0 / vec2<f32>(textureDimensions(source));
    var sum: vec3<f32> = tap(uv + texel * vec2<f32>(-1.0, 0.0));
    sum += tap(uv + texel * vec2<f32>(1.0, 0.0));
    sum += tap(uv + texel * vec2<f32>(0.0, -1.0));
    sum += tap(uv + texel * vec2<f32>(0.0, 1.0));
    sum += tap(uv + texel * vec2<f32>(-0.5, -0.5)) * 2.0;
    sum += tap(uv + texel * vec2<f32>(0.5, -0.5)) * 2.0;
    sum += tap(uv + texel * vec2<f32>(-0.5, 0.5)) * 2.0;
    sum += tap(uv + texel * vec2<f32>(0.5, 0.5)) * 2.0;
    return sum / 12.0;
}

// One level onto the one above it, twice its size.
@fragment
fn fs_up(in: VertexOut) -> @location(0) vec4<f32> {
    return vec4<f32>(enlarged(in.uv), 1.0);
}

// The first level onto the scene.
@fragment
fn fs_glow(in: VertexOut) -> @location(0) vec4<f32> {
    return vec4<f32>(enlarged(in.uv) * params.intensity, 1.0);
}
