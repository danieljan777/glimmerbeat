struct Uniforms {
    size: vec2f,
    rotation: f32,
    direction: f32,
    pinch: f32,
}
@group(0) @binding(0) var<uniform> u: Uniforms;

struct Ring {
    @location(0) a: vec4f, // age, bass, mid, high
    @location(1) b: vec4f, // hue, quiet, phase, seed
}

struct Out {
    @builtin(position) position: vec4f,
    @location(0) color: vec3f,   // linear, already scaled by alpha
    @location(1) offset: vec2f,  // pixels from the centre of the stroke or dot
    @location(2) half_width: f32,
}

const PI = 3.14159265;
const TAU = 6.2831853;
const SEGMENTS = 84.0;

struct Placed {
    z: f32,
    radius: f32,
    angle: f32,
    alpha: f32,
    scale: f32,
}

fn place(ring: Ring) -> Placed {
    let age = ring.a.x;
    let z = exp(-0.48 * age);
    let outer = 1.05 * length(u.size) * 0.5;
    let radius = outer * z * (1.0 - 0.09 * u.pinch * (1.0 - z));
    let scale = u.size.y / 1080.0;
    var alpha = select(0.28 + 0.6 * ring.a.y, 0.12, ring.b.y > 0.5);
    alpha *= min(1.0, age * 4.0) * min(1.0, radius / (60.0 * scale));
    return Placed(z, radius, u.rotation + age * 0.62 * u.direction, alpha, scale);
}

// Same HSL the approved preview used, converted to linear light.
fn colour(hue: f32, saturation: f32, lightness: f32) -> vec3f {
    let k = (vec3f(0.0, 8.0, 4.0) + hue / 30.0) % vec3f(12.0);
    let a = saturation * min(lightness, 1.0 - lightness);
    let srgb = lightness - a * clamp(min(k - 3.0, 9.0 - k), vec3f(-1.0), vec3f(1.0));
    return pow(max(srgb, vec3f(0.0)), vec3f(2.2));
}

fn to_clip(pixel: vec2f) -> vec4f {
    return vec4f(pixel.x / u.size.x * 2.0, -pixel.y / u.size.y * 2.0, 0.0, 1.0);
}

@vertex
fn ring_vertex(@builtin(vertex_index) index: u32, ring: Ring) -> Out {
    let p = place(ring);
    let t = f32(index / 2u) / SEGMENTS * TAU;
    let side = select(-1.0, 1.0, index % 2u == 1u);
    let sector = TAU / 7.0;
    let polygon = cos(PI / 7.0) / cos((t % sector) - PI / 7.0);
    let wave = 1.0 + 0.11 * ring.a.z * sin(t * 14.0 + ring.b.z * 3.0);
    let width = max(0.5, (1.0 + 7.0 * ring.a.y * ring.a.y) * p.z) * p.scale;
    let reach = width * 0.5 + 1.0;
    let radius = p.radius * polygon * wave + side * reach;
    let angle = t + p.angle;

    var out: Out;
    out.position = to_clip(vec2f(cos(angle), sin(angle)) * radius);
    out.color = colour(ring.b.x, 0.85, 0.55 + 0.15 * ring.a.y) * p.alpha;
    out.offset = vec2f(side * reach, 0.0);
    out.half_width = width * 0.5;
    return out;
}

@fragment
fn ring_fragment(in: Out) -> @location(0) vec4f {
    let cover = clamp(in.half_width + 0.5 - abs(in.offset.x), 0.0, 1.0);
    return vec4f(in.color * cover, cover);
}

@vertex
fn spark_vertex(@builtin(vertex_index) index: u32, ring: Ring) -> Out {
    var corners = array<vec2f, 6>(
        vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(-1.0, 1.0),
        vec2f(-1.0, 1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0),
    );
    let p = place(ring);
    let j = f32(index / 6u);
    let t = ring.b.w + j * 1.047 + sin(j * 9.0 + ring.b.w) * 0.4;
    let distance = p.radius * (1.0 + 0.07 * sin(j * 5.0 + ring.b.w * 3.0));
    let size = max(0.6, 3.2 * p.z) * p.scale;
    // Rings without enough treble collapse to nothing.
    let visible = select(0.0, 1.0, ring.a.w > 0.25);
    let corner = corners[index % 6u] * (size + 1.0) * visible;
    let angle = t + p.angle;

    var out: Out;
    out.position = to_clip(vec2f(cos(angle), sin(angle)) * distance + corner);
    out.color = colour(ring.b.x + 60.0, 1.0, 0.82) * p.alpha * ring.a.w;
    out.offset = corner;
    out.half_width = size;
    return out;
}

@fragment
fn spark_fragment(in: Out) -> @location(0) vec4f {
    let cover = clamp(in.half_width + 0.5 - length(in.offset), 0.0, 1.0);
    return vec4f(in.color * cover, cover);
}
