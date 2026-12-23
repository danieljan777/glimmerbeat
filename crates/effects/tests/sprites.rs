mod common;

use common::*;
use glimmerbeat_analysis::AudioFeatures;
use glimmerbeat_effects::sprites::{Scene, Sprite, SpriteEffect};
use glimmerbeat_effects::{Effect, EffectId, Quality, SCENE_FORMAT};

struct Fixed(Vec<Sprite>);

impl Scene for Fixed {
    fn update(&mut self, _: &AudioFeatures, _: f32) {}
    fn draw(&self, _: f32, out: &mut Vec<Sprite>) {
        out.extend_from_slice(&self.0);
    }
    fn set_quality(&mut self, _: Quality) {}
}

const SIZE: [u32; 2] = [200, 100];
const INK: [f32; 4] = [0.8, 0.4, 0.2, 0.0];

fn dot(size: f32, soft: f32, color: [f32; 4]) -> Sprite {
    Sprite::dot([0.0, 0.5], size, soft, color)
}

fn render(gpu: &Gpu, sprites: Vec<Sprite>, size: [u32; 2]) -> Vec<[f32; 4]> {
    let mut effect = SpriteEffect::new(&gpu.device, EffectId::Fireflies, Fixed(sprites));
    let target = texture(gpu, [size[0].max(1), size[1].max(1)], SCENE_FORMAT);
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    effect.render(&gpu.queue, &mut encoder, &target.create_view(&Default::default()), size);
    gpu.queue.submit([encoder.finish()]);
    read_scene(gpu, &target)
}

fn at(pixels: &[[f32; 4]], x: usize, y: usize) -> [f32; 4] {
    pixels[y * SIZE[0] as usize + x]
}

/// The red light added to the background.
fn total(pixels: &[[f32; 4]]) -> f32 {
    pixels.iter().map(|p| (p[0] - 0.0015) as f64).sum::<f64>() as f32
}

#[test]
fn a_dot_is_round_with_a_smooth_edge() {
    let gpu = gpu();
    let pixels = render(&gpu, vec![dot(0.4, 0.0, INK)], SIZE);
    // A disc forty pixels across, not a square.
    let area = total(&pixels) / INK[0];
    assert!((area - 1256.6).abs() < 25.0, "{area}");
    assert!((at(&pixels, 100, 50)[0] - 0.8).abs() < 0.01);
    assert!(at(&pixels, 82, 32)[0] < 0.01, "no corners");
    assert!(pixels.iter().any(|p| p[0] > 0.1 && p[0] < 0.7), "no staircase");
}

#[test]
fn a_dot_moves_by_less_than_a_pixel() {
    let gpu = gpu();
    let middle = |x: f32| {
        let pixels = render(&gpu, vec![Sprite::dot([x, 0.5], 0.05, 0.0, INK)], SIZE);
        pixels.iter().enumerate().map(|(i, p)| (i % SIZE[0] as usize) as f32 * (p[0] - 0.0015)).sum::<f32>() / total(&pixels)
    };
    let step = middle(0.003) - middle(0.0);
    assert!((step - 0.3).abs() < 0.1, "{step}");
}

#[test]
fn a_line_is_unbroken_and_joins_without_a_seam() {
    let gpu = gpu();
    let halves = vec![
        Sprite::line([-0.5, 0.5], [0.003, 0.5], 0.06, INK),
        Sprite::line([0.003, 0.5], [0.5, 0.5], 0.06, INK),
    ];
    let pixels = render(&gpu, halves, SIZE);
    for x in 52..148 {
        assert!((at(&pixels, x, 50)[0] - 0.8).abs() < 0.02, "{x}: {}", at(&pixels, x, 50)[0]);
    }
    assert!(at(&pixels, 100, 56)[0] < 0.01 && at(&pixels, 45, 50)[0] < 0.01);
}

#[test]
fn works_at_4k() {
    let gpu = gpu();
    let pixels = render(&gpu, vec![dot(0.1, 0.0, INK)], [3840, 2160]);
    let area = total(&pixels) / INK[0];
    assert!((area / (std::f32::consts::PI * 108.0 * 108.0) - 1.0).abs() < 0.01, "{area}");
}

#[test]
fn soft_dot_fades_to_the_edge() {
    let gpu = gpu();
    let pixels = render(&gpu, vec![dot(0.4, 1.0, INK)], SIZE);
    assert!(at(&pixels, 100, 50)[0] > at(&pixels, 115, 50)[0] + 0.1);
    assert!(at(&pixels, 115, 50)[0] > 0.0);
    assert!(at(&pixels, 81, 31)[0] < 0.01, "the corner is dark");
}

#[test]
fn opaque_covers_light() {
    let gpu = gpu();
    let white = dot(0.2, 0.0, [1.0, 1.0, 1.0, 0.0]);
    let black = dot(0.2, 0.0, [0.0, 0.0, 0.0, 1.0]);
    let pixels = render(&gpu, vec![white, black], SIZE);
    assert!(at(&pixels, 100, 50)[0] < 0.001);
}

#[test]
fn a_tiny_dot_is_dimmed_not_grown() {
    let gpu = gpu();
    let pixels = render(&gpu, vec![dot(0.002, 0.0, [1.0, 1.0, 1.0, 0.0])], SIZE);
    // A fifth of a pixel across: about that much light, spread thinly.
    let sum = total(&pixels);
    assert!(sum > 0.01 && sum < 0.08, "{sum}");
}

#[test]
fn odd_windows_and_long_lists() {
    let gpu = gpu();
    for size in [[1, 1], [0, 0]] {
        render(&gpu, vec![dot(0.1, 0.0, INK)], size);
    }
    let many = render(&gpu, vec![dot(0.01, 0.0, [0.00001; 4]); 100_000], SIZE);
    assert!(many.iter().flatten().all(|v| v.is_finite()));
}

#[test]
fn works_on_opengl() {
    let gpu = gpu_on(wgpu::Backends::GL);
    let area = total(&render(&gpu, vec![dot(0.4, 0.0, INK)], SIZE)) / INK[0];
    assert!((area - 1256.6).abs() < 25.0, "{area}");
}

#[test]
fn loud_tour_does_not_flood() {
    use glimmerbeat_effects::{fireflies::Fireflies, fireworks::Fireworks, ripples::Ripples};
    use glimmerbeat_effects::{kaleidoscope::Kaleidoscope, tunnel::Tunnel};
    let gpu = gpu();
    let loud = |beat: f32| AudioFeatures { bass: 1.0, mid: 1.0, high: 1.0, loudness: 1.0, beat, ..Default::default() };
    let scenes: [(&str, Box<dyn Scene>); 5] = [
        ("fireflies", Box::new(Fireflies::new(1, Quality::High))),
        ("fireworks", Box::new(Fireworks::new(1, Quality::High))),
        ("ripples", Box::new(Ripples::new(1, Quality::High))),
        ("tunnel", Box::new(Tunnel::new(1, Quality::High))),
        ("kaleidoscope", Box::new(Kaleidoscope::new(1, Quality::High))),
    ];
    for (name, mut scene) in scenes {
        let mut most = 0.0f32;
        for step in 1..=240 {
            scene.update(&loud(if step % 30 == 0 { 1.0 } else { 0.0 }), 1.0 / 60.0);
            if step % 40 == 0 {
                let mut list = Vec::new();
                scene.draw(SIZE[0] as f32 / SIZE[1] as f32, &mut list);
                let pixels = render(&gpu, list, SIZE);
                let mean = pixels.iter().map(|p| (p[0] + p[1] + p[2]).min(3.0) / 3.0).sum::<f32>() / pixels.len() as f32;
                most = most.max(mean);
            }
        }
        assert!(most < 0.15, "{name} {most}");
    }
}
