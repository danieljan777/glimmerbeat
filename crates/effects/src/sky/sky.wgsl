// Three parts: soft clouds, worked out coarsely and smoothly enlarged; the sky
// behind the stars, with the hills; and the stars, one round dot each.
// `p` is in window heights: x from the middle, y up from the bottom.
struct Uniforms {
    frame: vec4f,  // width, height, phase, rotation
    colour: vec4f, // hue, shift, calm, seed
    sound: vec4f,  // bass, high
    views: vec4f,  // stars, milky way, aurora, noise octaves
    meteor: vec4f, // from, along
    extra: vec4f,  // meteor age, block size in pixels
    waves: array<vec4f, 8>, // age and strength of the latest beats
}
@group(0) @binding(0) var<uniform> u: Uniforms;
@group(1) @binding(0) var clouds: texture_2d<f32>;
@group(1) @binding(1) var smooth_clouds: sampler;

const TAU = 6.2831853;
// The point above the window the star field turns about.
const POLE = vec2f(0.0, 1.2);

@vertex
fn vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let uv = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(uv * 2.0 - 1.0, 0.0, 1.0);
}

// A number in 0..1 that stays with a grid cell.
fn hash(cell: vec2i, salt: u32) -> f32 {
    var x = bitcast<u32>(cell.x) * 0x8da6b343u + bitcast<u32>(cell.y) * 0xd8163841u
        + (salt + u32(u.colour.w * 1048576.0)) * 0xcb1ab31fu;
    x = (x ^ (x >> 16u)) * 0x7feb352du;
    x = (x ^ (x >> 15u)) * 0x846ca68bu;
    return f32((x ^ (x >> 16u)) >> 8u) / 16777216.0;
}

// Smooth noise, 0..1.
fn noise(p: vec2f, salt: u32) -> f32 {
    let cell = vec2i(floor(p));
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let low = mix(hash(cell, salt), hash(cell + vec2i(1, 0), salt), s.x);
    let high = mix(hash(cell + vec2i(0, 1), salt), hash(cell + vec2i(1, 1), salt), s.x);
    return mix(low, high, s.y);
}

// HSL as in the other effects, in linear light.
fn hsl(hue: f32, saturation: f32, lightness: f32) -> vec3f {
    let h = hue - 360.0 * floor(hue / 360.0);
    let k = (vec3f(0.0, 8.0, 4.0) + h / 30.0) % vec3f(12.0);
    let a = saturation * min(lightness, 1.0 - lightness);
    let srgb = lightness - a * clamp(min(k - 3.0, 9.0 - k), vec3f(-1.0), vec3f(1.0));
    return pow(max(srgb, vec3f(0.0)), vec3f(2.2));
}

fn turn(p: vec2f, angle: f32) -> vec2f {
    let c = cos(angle);
    let s = sin(angle);
    return vec2f(c * p.x - s * p.y, s * p.x + c * p.y);
}

fn to_pixel(p: vec2f) -> vec2f {
    return vec2f(p.x * u.frame.y + u.frame.x * 0.5, u.frame.y * (1.0 - p.y));
}

// The ring of light a beat sends across the sky.
// The strongest of them, so that quick beats do not pile up.
fn wave(p: vec2f) -> f32 {
    let out = distance(p, vec2f(0.0, 0.55));
    var most = 0.0;
    for (var i = 0u; i < 8u; i++) {
        let w = u.waves[i];
        let off = out - w.x * 1.4;
        most = max(most, w.y * exp(-off * off / 0.012 - w.x * 1.5));
    }
    return most;
}

// The ripples cross the aurora from left to right.
fn ripples(x: f32) -> f32 {
    var most = 0.0;
    for (var i = 0u; i < 8u; i++) {
        let w = u.waves[i];
        let off = x - (w.x * 2.4 - 1.2);
        most = max(most, w.y * exp(-off * off / 0.03 - 0.5 * w.x));
    }
    return most;
}

// Several layers of noise, each finer and weaker; 0..1.
fn fbm(p: vec2f, salt: u32) -> f32 {
    var sum = 0.0;
    var total = 0.0;
    var weight = 0.5;
    var at = p;
    for (var i = 0u; i < u32(u.views.w); i++) {
        sum += weight * noise(at, salt + i);
        total += weight;
        weight *= 0.55;
        at *= 2.1;
    }
    return sum / total;
}

// Where `p` lies along and across the Milky Way.
const BAND_CENTRE = vec2f(0.0, 0.62);
const BAND = vec2f(0.9, 0.436);

fn band_hue(along: f32) -> f32 {
    // `shift` turns the colours a whole circle, so it has no seam.
    return u.colour.x + 150.0 * sin(along * 2.6 + TAU * u.colour.y);
}

fn milky_way(at: vec2f) -> vec3f {
    let q = vec2f(dot(at - BAND_CENTRE, BAND), dot(at - BAND_CENTRE, vec2f(-BAND.y, BAND.x)));
    let density = exp(-q.y * q.y / 0.03);
    if (density < 0.004) {
        return vec3f(0.0);
    }
    let drift = vec2f(cos(u.frame.z), sin(u.frame.z)) * 0.3;
    let dust = fbm(q * 6.0 + drift, 60u);
    // A dark lane splits the band down the middle.
    let lane = smoothstep(0.45, 0.7, fbm(q * 9.0 + 7.0, 70u)) * exp(-q.y * q.y / 0.003);
    let cloud = density * (0.15 + 1.7 * dust * dust) * (1.0 - 0.75 * lane);
    let hue = band_hue(q.x) + 80.0 * (dust - 0.5);
    let bright = 0.45 + 0.75 * u.sound.x;
    return hsl(hue, 0.85, 0.6) * cloud * 0.22 * bright * (1.0 + 1.2 * wave(at));
}

fn aurora(at: vec2f) -> vec3f {
    let swing = (u.colour.x - 260.0) * 0.4;
    let ripple = ripples(at.x);
    var light = vec3f(0.0);
    for (var i = 0u; i < 3u; i++) {
        let f = f32(i);
        // Noise walked round a circle comes back to where it was.
        let round_trip = vec2f(cos(u.frame.z + f * 2.0), sin(u.frame.z + f * 2.0)) * 1.5;
        let bend = fbm(vec2f(at.x * 2.2 + f * 7.0, 0.0) + round_trip, 80u + i * 8u) - 0.5;
        let base = 0.34 + 0.13 * f + 0.07 * sin(at.x * 3.1 + 2.0 * u.frame.z + f * 2.4) + 0.3 * bend + 0.035 * ripple;
        let above = at.y - base;
        let tall = (0.03 + 0.11 * u.sound.x) * (0.4 + 1.3 * noise(vec2f(at.x * 5.0 + f * 3.0, 0.0) + round_trip * 3.0, 85u + i));
        // A soft lower edge: a hard one reads as another line of hills.
        let shape = smoothstep(-0.05, 0.015, above) * exp(-max(above, 0.0) / tall);
        if (shape < 0.002) {
            continue;
        }
        // Each curtain fades in and out along the sky, so it is a ribbon, not a wall.
        let here = smoothstep(0.3, 0.65, noise(vec2f(at.x * 1.3 + f * 9.0, f) + round_trip, 87u));
        let ray = noise(vec2f(at.x * 30.0 + f * 11.0, 0.0) + round_trip * 6.0, 88u + i);
        let stripes = 1.0 - 0.25 * u.sound.y * (1.0 + sin(at.x * 260.0 + 40.0 * u.frame.z));
        let height = clamp(above / (2.2 * tall), 0.0, 1.0);
        let colour = mix(hsl(140.0 + swing, 0.9, 0.55), hsl(285.0 + swing, 0.85, 0.55), height);
        light += colour * shape * (0.2 + 0.8 * here) * (0.15 + 1.6 * ray * ray) * stripes;
    }
    return light * 0.34 * (1.0 + 1.2 * ripple);
}

fn shooting_star(p: vec2f) -> vec3f {
    let age = u.extra.x;
    if (age < 0.0) {
        return vec3f(0.0);
    }
    let along = u.meteor.zw;
    let head = age / 0.8;
    let t = clamp(dot(p - u.meteor.xy, along) / dot(along, along), max(0.0, head - 0.35), min(1.0, head));
    let off = distance(p, u.meteor.xy + along * t) * u.frame.y;
    let tail = clamp(1.0 - (head - t) / 0.35, 0.0, 1.0);
    // Thinning towards its end, with a soft glow round it.
    let half = u.frame.y * 0.0016 * (0.35 + 0.65 * tail);
    let line = clamp(half - off + 0.5, 0.0, 1.0) + 0.25 * exp(-off / (half * 3.0));
    return vec3f(1.0, 0.95, 0.85) * line * tail * tail * (1.0 - head * head) * 1.6;
}

// How high the black hills and spruces reach at `x`: between 0.06 and 0.22.
fn ground(x: f32) -> f32 {
    let hill = 0.075 + 0.075 * noise(vec2f(x * 2.2, 0.5), 50u) + 0.02 * noise(vec2f(x * 9.0, 0.5), 51u);
    let cell = vec2i(i32(floor(x / 0.022)), 0);
    let tall = hash(cell, 52u);
    if (tall < 0.35) {
        return hill;
    }
    let off = abs(fract(x / 0.022) - 0.5) * 2.0;
    // A pointed top with ragged branches.
    let height = 0.05 * tall * (1.0 - off) * (1.0 + 0.25 * step(0.5, fract(off * 3.0)));
    return hill + min(height, 0.05);
}

// A silent sky turns cool and a little dim.
fn cooled(light: vec3f) -> vec3f {
    let calm = u.colour.z;
    let grey = dot(light, vec3f(0.2126, 0.7152, 0.0722));
    return mix(light, grey * vec3f(0.5, 0.8, 1.7), calm) * (1.0 - 0.25 * calm);
}

fn at_pixel(pixel: vec2f) -> vec2f {
    return vec2f(pixel.x - u.frame.x * 0.5, u.frame.y - pixel.y) / u.frame.y;
}

// How much of this pixel the hills hide: partly, along their edge.
fn hidden(p: vec2f) -> f32 {
    // Nothing reaches higher than 0.22, so most pixels need no noise.
    if (p.y >= 0.23) {
        return 0.0;
    }
    return clamp((ground(p.x) - p.y) * u.frame.y + 0.5, 0.0, 1.0);
}

// One texel here is one block of the screen.
@fragment
fn cloud(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let p = at_pixel(position.xy * u.extra.y);
    // The faint ring among the stars, then the views that are there.
    var light = vec3f(0.3, 0.45, 1.0) * wave(p) * u.views.x * 0.012;
    if (u.views.y > 0.0) {
        light += milky_way(p) * u.views.y;
    }
    if (u.views.z > 0.0) {
        light += aurora(p) * u.views.z;
    }
    return vec4f(light, 1.0);
}

@fragment
fn backdrop(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let p = at_pixel(position.xy);
    let hill = hidden(p);
    if (hill >= 1.0) {
        return vec4f(0.0, 0.0, 0.0, 1.0);
    }
    let across = vec2f(textureDimensions(clouds)) * u.extra.y;
    let light = shooting_star(p) + textureSampleLevel(clouds, smooth_clouds, position.xy / across, 0.0).rgb;
    // #05040a, a little bluer towards the horizon.
    let background = vec3f(0.0015, 0.0012, 0.003) + vec3f(0.001, 0.003, 0.012) * exp(-p.y * 4.0);
    return vec4f((background + cooled(light)) * (1.0 - hill), 1.0);
}

struct Star {
    // Small and large ones turn about the pole; those of the band stay in it.
    @location(0) at: vec2f,
    // size 0..1, how coloured it is, twinkles per loop, layer (0 small, 1 large, 2 band)
    @location(1) look: vec4f,
}

struct Placed {
    @builtin(position) position: vec4f,
    @location(0) light: vec3f,
    @location(1) from_middle: vec2f, // in pixels
    @location(2) @interpolate(flat) radius: f32,
}

@vertex
fn star(@builtin(vertex_index) i: u32, s: Star) -> Placed {
    var corners = array<vec2f, 6>(
        vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(-1.0, 1.0),
        vec2f(-1.0, 1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0),
    );
    let size = s.look.x;
    let layer = u32(s.look.w);
    var sides = array<f32, 3>(0.0022, 0.0055, 0.0016);
    var centre = turn(s.at, u.frame.w) + POLE;
    var tint = u.colour.x + 140.0 * (noise((s.at + POLE) * 2.0, 90u) - 0.5);
    var shown = u.views.x + 0.5 * u.views.y + 0.3 * u.views.z;
    var bright = 0.3 + 0.9 * size * size;
    if (layer == 0u) {
        bright *= 0.6;
    }
    if (layer == 2u) {
        centre = BAND_CENTRE + BAND * s.at.x + vec2f(-BAND.y, BAND.x) * s.at.y;
        tint = band_hue(s.at.x) + 30.0;
        shown = u.views.y;
        bright *= (0.45 + 0.75 * u.sound.x) * (0.7 + 0.8 * u.sound.y);
    }
    let swell = 1.0 + 0.6 * u.sound.x * step(0.6, size);
    // A round dot; under a pixel across it is as much fainter instead.
    let wanted = sides[layer] * u.frame.y * (0.8 + 0.7 * size) * swell;
    let n = max(1.0, wanted);
    bright *= min(1.0, wanted * wanted);
    // Room for the smooth edge and a faint glow.
    let reach = corners[i] * (n * 1.3 + 1.0);
    var pixel = to_pixel(centre) + reach;
    // Nothing to draw: fold the square away.
    if (shown <= 0.0) {
        pixel = vec2f(-10.0);
    }
    // Twinkling: whole multiples of the phase, so it comes round without a seam.
    let twinkle = 1.0 + 0.6 * u.sound.y * sin(s.look.z * u.frame.z + TAU * size);
    let white = mix(vec3f(0.75, 0.82, 1.0), hsl(tint, 0.85, 0.65), s.look.y);
    let light = white * bright * twinkle * (1.0 + 1.8 * wave(centre) * u.views.x) * shown;

    var out: Placed;
    out.position = vec4f(pixel.x / u.frame.x * 2.0 - 1.0, 1.0 - pixel.y / u.frame.y * 2.0, 0.0, 1.0);
    out.light = cooled(light);
    out.from_middle = reach;
    out.radius = n * 0.5;
    return out;
}

@fragment
fn star_light(in: Placed) -> @location(0) vec4f {
    let d = length(in.from_middle);
    let core = clamp(in.radius - d + 0.5, 0.0, 1.0);
    let glow = 0.18 * max(0.0, 1.0 - d / (in.radius * 2.6 + 1.0));
    return vec4f(in.light * (core + glow) * (1.0 - hidden(at_pixel(in.position.xy))), 1.0);
}
