// Keeps the average screen brightness from rising faster than the given step.
@group(0) @binding(0) var smp: sampler;
@group(0) @binding(1) var source: texture_2d<f32>;
@group(0) @binding(3) var average: texture_2d<f32>;
@group(0) @binding(4) var previous: texture_2d<f32>;
@group(0) @binding(5) var<uniform> step_up: vec4f;

struct Out {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn fullscreen(@builtin(vertex_index) i: u32) -> Out {
    let uv = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Out(vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0), uv);
}

// Full resolution -> 256x256 luminance, 16 taps across each footprint.
@fragment
fn luma(in: Out) -> @location(0) vec4f {
    var sum = 0.0;
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            let offset = (vec2f(f32(x), f32(y)) - 1.5) / (4.0 * 256.0);
            let c = textureSampleLevel(source, smp, in.uv + offset, 0.0).rgb;
            sum += dot(c, vec3f(0.2126, 0.7152, 0.0722));
        }
    }
    return vec4f(vec3f(sum / 16.0), 1.0);
}

// Exact 4x4 box average.
@fragment
fn reduce(in: Out) -> @location(0) vec4f {
    let texel = 1.0 / vec2f(textureDimensions(source));
    var sum = vec3f(0.0);
    for (var i = 0u; i < 4u; i++) {
        let offset = vec2f(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
        sum += textureSample(source, smp, in.uv + offset * texel).rgb;
    }
    return vec4f(sum * 0.25, 1.0);
}

@fragment
fn limit() -> @location(0) vec4f {
    let now = textureLoad(average, vec2i(0), 0).r;
    let before = textureLoad(previous, vec2i(0), 0).r;
    let gain = min(1.0, (before + step_up.x) / max(now, 1e-4));
    return vec4f(now * gain, gain, 0.0, 1.0);
}

@fragment
fn present(in: Out) -> @location(0) vec4f {
    let gain = textureLoad(previous, vec2i(0), 0).g;
    let size = vec2f(textureDimensions(source));
    let c = textureLoad(source, vec2i(min(in.uv * size, size - 1.0)), 0).rgb;
    return vec4f(c * gain, 1.0);
}
