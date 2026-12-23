// One ray a pixel through a grid of cells. Walls are milky ribbons of light,
// the floor mirrors them dimly, the sky holds stars.
struct Uniforms {
    view: vec4f,  // width, height, tan across, tan up
    eye: vec4f,   // x, y, heading, height
    look: vec4f,  // hue, flow, beat glow, awake
    sound: vec4f, // bass, high, flight of the sparks
    grid: array<vec4u, 32>,
}
@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var grain: texture_2d<f32>;
@group(0) @binding(2) var tiling: sampler;
@group(1) @binding(0) var picture: texture_2d<f32>;
@group(1) @binding(1) var smoothing: sampler;
@group(1) @binding(2) var hits: texture_2d<f32>;

const TAU = 6.2831853;
const TALL = 1.4;

struct Screen {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f, // -1..1, up is positive
}

@vertex
fn vertex(@builtin(vertex_index) i: u32) -> Screen {
    let corner = vec2f(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
    return Screen(vec4f(corner, 0.0, 1.0), corner);
}

fn texel(c: vec2i) -> f32 {
    return textureLoad(grain, c & vec2i(255), 0).r;
}

// Smooth noise that repeats every 256: the filtering of the card, eased.
fn noise(p: vec2f) -> f32 {
    let f = fract(p);
    let at = floor(p) + f * f * (3.0 - 2.0 * f) + 0.5;
    return textureSampleLevel(grain, tiling, at / 256.0, 0.0).r;
}

fn open(c: vec2i) -> bool {
    let w = vec2u(c & vec2i(63));
    let i = w.y * 64u + w.x;
    return (u.grid[i / 128u][(i / 32u) % 4u] & (1u << (i % 32u))) != 0u;
}

struct Hit {
    far: f32,  // along the view, not along the ray
    face: i32, // 0 across x, 1 across y
    line: i32, // the grid line hit
}

fn cast_ray(start: vec2f, way: vec2f) -> Hit {
    var cell = vec2i(floor(start));
    let step = vec2i(sign(way));
    let each = 1.0 / max(abs(way), vec2f(1e-6));
    var next = select(start - floor(start), floor(start) + 1.0 - start, way > vec2f(0.0)) * each;
    for (var i = 0; i < 32; i++) {
        let face = select(1, 0, next.x < next.y);
        cell[face] += step[face];
        if (!open(cell)) {
            return Hit(next[face], face, cell[face] + select(0, 1, step[face] < 0));
        }
        next[face] += each[face];
    }
    return Hit(64.0, 0, 0);
}

// A soft, vivid colour for a place on the wheel.
fn tint(hue: f32) -> vec3f {
    let c = clamp(abs(fract(hue + vec3f(0.0, 0.6666667, 0.3333333)) * 6.0 - 3.0) - 1.0, vec3f(0.0), vec3f(1.0));
    return mix(vec3f(0.04), c * c, 0.92);
}

// The wall as still, dull water shows it: one soft layer is all a blurred
// mirror needs, and the floor is a third of the screen.
fn mirrored_wall(s: f32, z: f32) -> vec3f {
    let drift = u.look.y * 256.0;
    let soft = noise(vec2f(s * 4.0 - drift, z * 1.2 + drift));
    let ribbon = smoothstep(0.3, 0.85, soft);
    let hue = u.look.x + 0.16 * sin(s * TAU * 5.0 / 64.0 + u.look.y * TAU)
        + 0.12 * sin(s * TAU * 13.0 / 64.0 - u.look.y * TAU * 2.0) + 0.14 * (z / TALL - 0.5);
    let light = (0.05 + 0.75 * ribbon) * (1.0 - smoothstep(0.3, TALL, z)) + 0.22 * exp(-z * 5.0);
    return tint(hue) * light * (0.45 + 0.55 * u.sound.x) * (1.0 + 0.45 * u.look.z) * u.look.w;
}

// The colour of the wall at `s` along it and `z` above the floor.
fn wall(s: f32, z: f32, pixel: f32) -> vec3f {
    // Whole numbers of waves in 64 cells, so nothing jumps where the grid wraps.
    let drift = u.look.y * 256.0;
    let bend = noise(vec2f(s * 4.0 + drift, z * 3.0)) - 0.5;
    let broad = noise(vec2f(s * 4.0 + bend * 3.0 - drift, z * 1.2 + drift));
    let fine = noise(vec2f(s * 12.0 + bend * 6.0 + drift, z * 2.5 - drift * 2.0));
    let ribbon = smoothstep(0.3, 0.85, broad * 0.65 + fine * 0.35);
    let hue = u.look.x + 0.16 * sin(s * TAU * 5.0 / 64.0 + u.look.y * TAU)
        + 0.12 * sin(s * TAU * 13.0 / 64.0 - u.look.y * TAU * 2.0) + 0.14 * (bend + z / TALL - 0.5);
    // Milky: the colour whitens where the ribbon is thickest.
    let colour = mix(tint(hue), vec3f(0.75, 0.8, 0.85), 0.28 * ribbon * ribbon);
    let rise = 1.0 - smoothstep(0.3, TALL, z);
    var light = (0.05 + 0.75 * ribbon) * rise + 0.22 * exp(-z * 5.0);
    // A thin bright seam where the wall meets the floor.
    let seam = max(0.012, pixel * 1.5);
    light += 0.7 * exp(-z * z / (seam * seam));
    return colour * light * (0.45 + 0.55 * u.sound.x) * (1.0 + 0.45 * u.look.z) * u.look.w;
}

struct Look {
    colour: vec3f,
    hit: Hit,
}

fn view_ray(across: f32) -> vec2f {
    let ahead = vec2f(cos(u.eye.z), sin(u.eye.z));
    let right = vec2f(ahead.y, -ahead.x);
    return ahead + right * across * u.view.z;
}

fn shade(uv: vec2f, hit: Hit) -> vec3f {
    let way = view_ray(uv.x);
    let slope = uv.y * u.view.w;
    let z = u.eye.w + hit.far * slope;
    let pixel = hit.far * 2.0 * u.view.w / u.view.y;
    let at = u.eye.xy + way * hit.far;
    let s = at[1 - hit.face] + f32(hit.line * 7);
    let side = select(1.0, 0.72, hit.face == 1);
    let fog = 1.0 - exp(-hit.far * 0.13);
    let mist = tint(u.look.x + 0.08) * 0.07 * u.look.w;
    if (hit.far < 60.0 && z >= 0.0 && z < TALL) {
        // The top of the wall melts into the sky.
        let cover = 1.0 - smoothstep(TALL * 0.75, TALL, z);
        let colour = mix(wall(s, z, pixel) * side, mist, fog);
        if (cover >= 1.0) {
            return colour;
        }
        return mix(sky_colour(uv), colour, cover);
    }
    if (z < 0.0) {
        // The floor: what the wall would look like in still, dull water.
        let ground = u.eye.w / -slope;
        let spot = u.eye.xy + way * ground;
        let ripple = 0.025 * sin(spot.x * 23.0) * sin(spot.y * 19.0);
        let mirrored = mirrored_wall(s + ripple, max(-z + ripple, 0.0)) * side;
        let dim = 0.28 * exp(z * 1.3);
        let haze = 1.0 - exp(-ground * 0.13);
        let water = mix(vec3f(0.0016, 0.0013, 0.0032) + mirrored * dim, mist, haze);
        // The seam runs a little onto the floor, so its edge makes no stairs.
        let seam = max(0.012, pixel * 1.5);
        if (hit.far >= 60.0 || -z > seam * 2.0) {
            return water;
        }
        return mix(water, mix(wall(s, 0.0, pixel) * side, mist, fog), exp(-z * z / (seam * seam)));
    }
    return mix(sky_colour(uv), mist, exp(-max(slope, 0.0) * 6.0) * fog);
}

fn sky_colour(uv: vec2f) -> vec3f {
    let base = vec3f(0.0015, 0.0012, 0.004);
    let across = uv.x * u.view.z;
    // Angles, so stars stay put while the runner turns.
    let round = fract((u.eye.z - atan(across)) / TAU);
    let up = atan(uv.y * u.view.w / sqrt(1.0 + across * across));
    let place = vec2f(round * 256.0, up * 40.0);
    let c = vec2i(floor(place));
    if (texel(c * vec2i(1, 3) + vec2i(17, 91)) < 0.93) {
        return base;
    }
    let middle = 0.25 + 0.5 * vec2f(texel(c + vec2i(53, 7)), texel(c + vec2i(11, 131)));
    // In radians, then in pixels.
    let off = (fract(place) - middle) * vec2f(TAU / 256.0, 1.0 / 40.0);
    let d = length(off) * u.view.y / (2.0 * u.view.w);
    let radius = u.view.y * (0.0008 + 0.0012 * texel(c + vec2i(200, 3)));
    return base + vec3f(0.6, 0.65, 0.8) * clamp(radius - d + 0.5, 0.0, 1.0) * u.look.w;
}

// Sparks streaming past; more of them the more treble there is.
fn sparks(uv: vec2f) -> vec3f {
    if (u.sound.y <= 0.0) {
        return vec3f(0.0);
    }
    let p = uv * vec2f(u.view.x / u.view.y, 1.0);
    let far = max(length(p), 0.03);
    let place = vec2f((atan2(p.y, p.x) / TAU + 0.5) * 48.0, log(far) * 4.0 - u.sound.z * 8.0);
    let c = vec2i(floor(place));
    // Eight kinds going outwards, so the flight can wrap.
    let key = vec2i(c.x, c.y & 7);
    if (texel(key * vec2i(3, 5) + vec2i(7, 29)) > 0.12 * u.sound.y) {
        return vec3f(0.0);
    }
    let off = (fract(place) - 0.5) * vec2f(far * TAU / 48.0, far / 4.0);
    let d = length(off) * u.view.y * 0.5;
    let radius = u.view.y * 0.0018 * min(far + 0.3, 1.2);
    let dot = clamp(radius - d + 0.5, 0.0, 1.0) + 0.25 * max(0.0, 1.0 - d / (radius * 4.0));
    let pale = mix(tint(u.look.x + 0.1), vec3f(0.9, 0.95, 1.0), 0.65);
    return pale * dot * 0.6 * smoothstep(0.12, 0.6, far) * u.look.w;
}

// One texel for each column and each of its two rays.
@fragment
fn find(@builtin(position) at: vec4f) -> @location(0) vec4f {
    // The column's middle, a quarter of a column to each side by the row.
    let column = floor(at.x) + 0.5 + select(-0.5, 0.5, at.y > 1.0);
    let hit = cast_ray(u.eye.xy, view_ray(column / u.view.x * 2.0 - 1.0));
    return vec4f(hit.far, f32(hit.face), f32(hit.line), 0.0);
}

fn found(column: i32, side: i32) -> Hit {
    let t = textureLoad(hits, vec2i(column, side), 0);
    return Hit(t.x, i32(t.y), i32(t.z));
}

@fragment
fn walls(in: Screen) -> @location(0) vec4f {
    // Two rays a pixel apart by half: where they meet the same face one shade
    // does, along the corners of walls both are taken.
    let half_pixel = vec2f(0.5 / u.view.x, 0.0);
    let column = i32(in.position.x);
    let left = found(column, 0);
    let right = found(column, 1);
    var colour: vec3f;
    if (left.face == right.face && left.line == right.line) {
        colour = shade(in.uv, Hit((left.far + right.far) * 0.5, left.face, left.line));
    } else {
        colour = (shade(in.uv - half_pixel, left) + shade(in.uv + half_pixel, right)) * 0.5;
    }
    return vec4f(colour + sparks(in.uv), 1.0);
}

@fragment
fn enlarge(in: Screen) -> @location(0) vec4f {
    let uv = vec2f(in.uv.x, -in.uv.y) * 0.5 + 0.5;
    return textureSampleLevel(picture, smoothing, uv, 0.0);
}
