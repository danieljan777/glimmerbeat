struct Uniforms {
    size: vec2f,
    focus: vec2f,
    orbit: f32,
    hue: f32,
    light: f32,
    swell: f32,
}
@group(0) @binding(0) var<uniform> u: Uniforms;

struct Out {
    @builtin(position) position: vec4f,
    @location(0) color: vec3f,
    @location(1) from_middle: vec2f, // in screen pixels
    @location(2) @interpolate(flat) radius: f32,
}

const DISTANCE = 3.9;
const EYE_HEIGHT = 1.0;
/// Half the height of the view at the dancer, in metres.
const HALF_HEIGHT = 1.2;
const HALF_WIDTH = 1.3;
/// Radius of one dot, in metres.
const RADIUS = 0.0062;

fn colour(hue: f32, saturation: f32, lightness: f32) -> vec3f {
    let k = (vec3f(0.0, 8.0, 4.0) + hue / 30.0) % vec3f(12.0);
    let a = saturation * min(lightness, 1.0 - lightness);
    let srgb = lightness - a * clamp(min(k - 3.0, 9.0 - k), vec3f(-1.0), vec3f(1.0));
    return pow(max(srgb, vec3f(0.0)), vec3f(2.2));
}

@vertex
fn vertex(
    @builtin(vertex_index) index: u32,
    @location(0) position: vec3f,
    @location(1) shade: f32,
) -> Out {
    var corners = array<vec2f, 6>(
        vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(-1.0, 1.0),
        vec2f(-1.0, 1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0),
    );
    // The camera circles the dancer; turning the world the other way is the same.
    let s = sin(u.orbit);
    let c = cos(u.orbit);
    let rel = position.xz - u.focus;
    let x = c * rel.x - s * rel.y;
    let z = DISTANCE + s * rel.x + c * rel.y;
    let y = position.y - EYE_HEIGHT;

    // Fill the height, unless a narrow window would cut the sides off.
    let aspect = u.size.x / u.size.y;
    let focal = DISTANCE / max(HALF_HEIGHT, HALF_WIDTH / aspect);
    let centre = vec2f(x * focal / aspect, y * focal) / z;
    // Never thinner than a screen pixel and a half.
    let size = RADIUS * select(u.swell, 1.0, shade < 0.0);
    let radius = max(0.75, size * focal / z * u.size.y * 0.5);
    // Room for the smooth edge and the glow round the dot.
    let reach = corners[index] * (radius * 2.0 + 1.0);
    let offset = reach * 2.0 / u.size;

    let on_floor = shade < 0.0;
    let brightness = abs(shade);
    // Nearer pixels are brighter, which reads as depth.
    let near = clamp(1.0 + (DISTANCE - z) * 0.55, 0.45, 1.5);
    var color = colour(u.hue + 50.0 * position.y, 0.85, 0.45 + 0.3 * brightness) * brightness * near * 0.5 * u.light * (0.45 + 0.4 * u.swell);
    if on_floor {
        color = colour(u.hue + 40.0, 0.7, 0.5) * brightness * 0.35;
    }

    var out: Out;
    out.position = vec4f(centre + offset, 0.0, 1.0);
    out.color = color;
    out.from_middle = reach;
    out.radius = radius;
    return out;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4f {
    let d = length(in.from_middle);
    // A bright round heart, brighter at its middle, in a soft glow.
    let core = clamp(in.radius - d + 0.5, 0.0, 1.0) * (1.25 - 0.5 * min(1.0, d / in.radius));
    let fade = max(0.0, 1.0 - d / (in.radius * 2.0 + 1.0));
    return vec4f(in.color * (core + 0.22 * fade * fade), 1.0);
}
