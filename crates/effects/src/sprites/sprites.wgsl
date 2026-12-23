struct Uniforms {
    size: vec4f, // width, height in pixels
}
@group(0) @binding(0) var<uniform> u: Uniforms;

struct Sprite {
    @location(0) pos: vec2f,
    @location(1) to: vec2f,
    @location(2) size: f32,
    @location(3) soft: f32,
    @location(4) color: vec4f,
}

struct Out {
    @builtin(position) position: vec4f,
    @location(0) color: vec4f,
    @location(1) local: vec2f, // along and across, in pixels from the middle
    @location(2) @interpolate(flat) half: vec2f, // half length, half width
    @location(3) @interpolate(flat) soft: f32,
}

fn to_pixel(p: vec2f) -> vec2f {
    return vec2f(p.x * u.size.y + u.size.x * 0.5, u.size.y * (1.0 - p.y));
}

@vertex
fn vertex(@builtin(vertex_index) i: u32, s: Sprite) -> Out {
    var corners = array<vec2f, 6>(
        vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(-1.0, 1.0),
        vec2f(-1.0, 1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0),
    );
    let a = to_pixel(s.pos);
    let b = to_pixel(s.to);
    let line = any(s.pos != s.to);
    var along = vec2f(1.0, 0.0);
    var half_length = 0.0;
    if (line && distance(a, b) > 0.0001) {
        along = normalize(b - a);
        half_length = distance(a, b) * 0.5;
    }
    // Thinner than a pixel: one pixel wide, and as much fainter.
    let wanted = s.size * u.size.y;
    let thin = min(1.0, wanted);
    let dim = select(thin * thin, thin, line);
    let half_width = max(wanted, 1.0) * 0.5;

    let reach = corners[i] * (vec2f(select(half_width, half_length, line), half_width) + 1.0);
    let pixel = (a + b) * 0.5 + along * reach.x + vec2f(-along.y, along.x) * reach.y;

    var out: Out;
    out.position = vec4f(pixel.x / u.size.x * 2.0 - 1.0, 1.0 - pixel.y / u.size.y * 2.0, 0.0, 1.0);
    out.color = s.color * dim;
    out.local = reach;
    // A negative half length marks a dot.
    out.half = vec2f(select(-1.0, half_length, line), half_width);
    out.soft = s.soft;
    return out;
}

// How much of a pixel `d` pixels from a centre line `half` wide is covered.
fn covered(d: f32, half: f32) -> f32 {
    return clamp(half - d + 0.5, 0.0, 1.0);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4f {
    var edge: f32;
    var out_from: f32;
    if (in.half.x < 0.0) {
        let d = length(in.local);
        edge = covered(d, in.half.y);
        out_from = d / in.half.y;
    } else {
        // Flat ends, each covering its share of the pixel it stops in.
        edge = covered(abs(in.local.y), in.half.y) * covered(abs(in.local.x), in.half.x);
        out_from = abs(in.local.y) / in.half.y;
    }
    let fade = clamp(1.0 - out_from, 0.0, 1.0);
    let glow = fade * fade * (3.0 - 2.0 * fade);
    var cover = edge;
    if (in.soft > 0.0) {
        cover = mix(edge, glow * select(1.0, covered(abs(in.local.x), in.half.x), in.half.x >= 0.0), in.soft);
    }
    return in.color * cover;
}
