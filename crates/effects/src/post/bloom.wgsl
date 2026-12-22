@group(0) @binding(0) var smp: sampler;
@group(0) @binding(1) var source: texture_2d<f32>;
@group(0) @binding(2) var glow: texture_2d<f32>;

struct Out {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn fullscreen(@builtin(vertex_index) i: u32) -> Out {
    let uv = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Out(vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0), uv);
}

// Four bilinear taps, one source texel out from the centre.
fn soft(uv: vec2f) -> vec3f {
    let texel = 1.0 / vec2f(textureDimensions(source));
    var sum = vec3f(0.0);
    for (var i = 0u; i < 4u; i++) {
        let offset = vec2f(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
        sum += textureSample(source, smp, uv + offset * texel).rgb;
    }
    return sum * 0.25;
}

@fragment
fn down(in: Out) -> @location(0) vec4f {
    return vec4f(soft(in.uv), 1.0);
}

// Alpha 0.5 blends half of the wider glow into the level above.
@fragment
fn up(in: Out) -> @location(0) vec4f {
    return vec4f(soft(in.uv), 0.5);
}

@fragment
fn composite(in: Out) -> @location(0) vec4f {
    let scene = textureSample(source, smp, in.uv).rgb;
    let halo = textureSample(glow, smp, in.uv).rgb;
    let c = mix(scene, halo, 0.3);
    // Unchanged up to 0.8, then rolls off towards 1.
    let over = max(c - vec3f(0.8), vec3f(0.0));
    let rolled = vec3f(0.8) + 0.2 * (vec3f(1.0) - exp(-over / 0.2));
    return vec4f(select(c, rolled, c > vec3f(0.8)), 1.0);
}
