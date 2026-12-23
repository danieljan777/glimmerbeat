mod common;

use common::*;
use glimmerbeat_analysis::AudioFeatures;
use glimmerbeat_effects::maze::MazeRun;
use glimmerbeat_effects::post::PostChain;
use glimmerbeat_effects::{Effect, EffectId, Quality, SCENE_FORMAT};

const DT: f32 = 1.0 / 60.0;
const SIZE: [u32; 2] = [320, 180];

fn run(effect: &mut MazeRun, f: AudioFeatures, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        effect.update(&f, DT);
    }
}

fn frame(gpu: &Gpu, effect: &mut MazeRun, size: [u32; 2]) -> Vec<[f32; 4]> {
    let target = texture(gpu, [size[0].max(1), size[1].max(1)], SCENE_FORMAT);
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    effect.render(&gpu.queue, &mut encoder, &target.create_view(&Default::default()), size);
    gpu.queue.submit([encoder.finish()]);
    read_scene(gpu, &target)
}

fn light(p: &[f32; 4]) -> f32 {
    p[0] + p[1] + p[2]
}

fn mean(pixels: &[[f32; 4]]) -> f32 {
    pixels.iter().map(light).sum::<f32>() / pixels.len() as f32
}

/// Mean light of a rectangle given in shares of the picture.
fn part(pixels: &[[f32; 4]], x: (f32, f32), y: (f32, f32)) -> f32 {
    let (w, h) = (SIZE[0] as f32, SIZE[1] as f32);
    let mut picked = Vec::new();
    for row in (y.0 * h) as usize..(y.1 * h) as usize {
        for column in (x.0 * w) as usize..(x.1 * w) as usize {
            picked.push(pixels[row * SIZE[0] as usize + column]);
        }
    }
    mean(&picked)
}

fn started(gpu: &Gpu, f: AudioFeatures) -> MazeRun {
    let mut maze = MazeRun::new(&gpu.device, 42, Quality::Medium);
    // Short enough to stay in the first straight corridor.
    run(&mut maze, f, 0.5);
    maze
}

#[test]
fn walls_on_both_sides() {
    let gpu = gpu();
    let mut maze = started(&gpu, sound(0.6));
    assert_eq!(maze.id(), EffectId::Maze);
    let pixels = frame(&gpu, &mut maze, SIZE);
    let sky = part(&pixels, (0.4, 0.6), (0.0, 0.2));
    for side in [(0.0, 0.2), (0.8, 1.0)] {
        let wall = part(&pixels, side, (0.25, 0.75));
        assert!(wall > 2.0 * sky && wall > 0.03, "wall {wall}, sky {sky}");
    }
    assert!(pixels.iter().flatten().all(|v| v.is_finite()));
}

#[test]
fn picture_changes_as_it_runs() {
    let gpu = gpu();
    let mut maze = started(&gpu, sound(0.6));
    let first = frame(&gpu, &mut maze, SIZE);
    run(&mut maze, sound(0.6), 1.0);
    assert!(first != frame(&gpu, &mut maze, SIZE));
}

#[test]
fn bass_lights_the_walls() {
    let gpu = gpu();
    let at = |bass: f32| mean(&frame(&gpu, &mut started(&gpu, sound(bass)), SIZE));
    assert!(at(1.0) >= 1.2 * at(0.0), "{} {}", at(1.0), at(0.0));
}

#[test]
fn silence_dims_but_shows() {
    let gpu = gpu();
    let loud = mean(&frame(&gpu, &mut started(&gpu, sound(0.6)), SIZE));
    let mut maze = MazeRun::new(&gpu.device, 42, Quality::Medium);
    run(&mut maze, AudioFeatures { silent: true, ..Default::default() }, 3.0);
    let quiet = mean(&frame(&gpu, &mut maze, SIZE));
    assert!(quiet < 0.7 * loud && quiet > 0.005, "{quiet} {loud}");
}

#[test]
fn loud_does_not_flood() {
    let gpu = gpu();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut maze = MazeRun::new(&gpu.device, 42, Quality::High);
    let mut post = PostChain::new(&gpu.device, format, SIZE, Quality::High);
    let out = texture(&gpu, SIZE, format);
    let view = out.create_view(&Default::default());
    let loud = |beat| AudioFeatures { bass: 1.0, mid: 1.0, high: 1.0, loudness: 1.0, beat, tempo: 140.0, ..Default::default() };
    let mut most = 0.0f32;
    for step in 1..=600 {
        maze.update(&loud(if step % 26 == 0 { 1.0 } else { 0.0 }), DT);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        maze.render(&gpu.queue, &mut encoder, post.scene_view(), SIZE);
        post.render(&gpu.queue, &mut encoder, &view, DT);
        gpu.queue.submit([encoder.finish()]);
        if step % 50 == 0 {
            let bytes = read_bytes(&gpu, &out, 4);
            let sum: u64 = bytes.chunks(4).map(|p| u64::from(p[0]) + u64::from(p[1]) + u64::from(p[2])).sum();
            most = most.max(sum as f32 / (bytes.len() / 4 * 3 * 255) as f32);
        }
    }
    // On screen values are brighter than linear ones: 0.45 on screen is about 0.17 linear.
    assert!(most < 0.45, "{most}");
}

#[test]
fn same_seed_same_picture() {
    let gpu = gpu();
    let of = |seed| {
        let mut maze = MazeRun::new(&gpu.device, seed, Quality::Medium);
        run(&mut maze, sound(0.5), 2.0);
        frame(&gpu, &mut maze, SIZE)
    };
    assert!(of(1) == of(1));
    assert!(of(1) != of(2));
}

#[test]
fn any_window_shape() {
    let gpu = gpu();
    let mut maze = started(&gpu, sound(0.5));
    for size in [[1, 1], [0, 0], [300, 900], [2400, 400], [320, 180]] {
        let pixels = frame(&gpu, &mut maze, size);
        assert!(pixels.iter().flatten().all(|v| v.is_finite()), "{size:?}");
    }
}

#[test]
fn works_on_opengl() {
    let gpu = gpu_on(wgpu::Backends::GL);
    let pixels = frame(&gpu, &mut started(&gpu, sound(0.6)), SIZE);
    assert!(mean(&pixels) > 0.02, "{}", mean(&pixels));
}

#[test]
fn every_quality_draws() {
    let gpu = gpu();
    let mut maze = started(&gpu, sound(0.6));
    for quality in [Quality::Low, Quality::Medium, Quality::High] {
        maze.set_quality(&gpu.device, quality);
        // Above the cap of the lower two, so the enlarging path runs as well.
        let pixels = frame(&gpu, &mut maze, [2560, 1600]);
        assert!(mean(&pixels) > 0.02, "{quality:?}: {}", mean(&pixels));
    }
}

/// Faster than this the walls flicker instead of flowing.
#[test]
fn walls_flow_slowly() {
    use glimmerbeat_effects::maze::wall_flow;
    assert!(wall_flow(0.0) > 0.0 && wall_flow(1.0) > wall_flow(0.0));
    assert!(wall_flow(1.0) <= 3.5, "{}", wall_flow(1.0));
}
