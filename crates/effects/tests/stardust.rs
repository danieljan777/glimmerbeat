mod common;

use common::*;
use glimmerbeat_analysis::AudioFeatures;
use glimmerbeat_effects::stardust::{Body, Clip, DanceState, MOTIONS, Motion, Particle, Show, Stardust, particle_count};
use glimmerbeat_effects::{Effect, EffectId, Quality, SCENE_FORMAT};

fn cloud(seed: u64, t: f32) -> (Vec<[f32; 3]>, Vec<Particle>) {
    let motion = Motion::decode(MOTIONS[0]).unwrap();
    let body = Body::new(&motion, particle_count(Quality::Medium), seed);
    let mut joints = Vec::new();
    motion.sample(t, &mut joints);
    let mut out = Vec::new();
    body.place(&joints, &body.rest(&joints), &mut out);
    (joints, out)
}

#[test]
fn particle_count_follows_quality() {
    assert_eq!(particle_count(Quality::Medium), 20_000);
    assert!(particle_count(Quality::Low) < particle_count(Quality::Medium));
    assert!(particle_count(Quality::Medium) < particle_count(Quality::High));
    assert_eq!(cloud(1, 0.0).1.len(), 20_000);
}

#[test]
fn same_seed_same_cloud() {
    assert_eq!(cloud(7, 2.0).1, cloud(7, 2.0).1);
    assert_ne!(cloud(7, 2.0).1, cloud(8, 2.0).1);
}

#[test]
fn particles_stay_near_skeleton() {
    for t in [0.0, 3.0, 7.5, 12.0] {
        let (joints, particles) = cloud(1, t);
        for p in particles {
            let nearest = joints
                .iter()
                .map(|j| j.iter().zip(p.position).map(|(a, b)| (a - b) * (a - b)).sum::<f32>().sqrt())
                .fold(f32::MAX, f32::min);
            assert!(nearest <= 0.6, "{nearest} m away: {:?} at {t}", p.position);
        }
    }
}

fn frame(gpu: &Gpu, dancer: &mut Stardust, size: [u32; 2]) -> Vec<[f32; 4]> {
    let target = texture(gpu, [size[0].max(1), size[1].max(1)], SCENE_FORMAT);
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    dancer.render(&gpu.queue, &mut encoder, &target.create_view(&Default::default()), size);
    gpu.queue.submit([encoder.finish()]);
    read_scene(gpu, &target)
}

fn lit(pixels: &[[f32; 4]]) -> usize {
    pixels.iter().filter(|p| p[0] + p[1] + p[2] > 0.05).count()
}

#[test]
fn renders_something() {
    let gpu = gpu();
    let mut dancer = Stardust::new(&gpu.device, 42, Quality::Medium).unwrap();
    assert_eq!(dancer.id(), EffectId::Stardust);
    for _ in 0..60 {
        dancer.update(&sound(0.5), 1.0 / 60.0);
    }
    let pixels = frame(&gpu, &mut dancer, [640, 360]);
    assert!(lit(&pixels) > 640 * 360 / 100, "{} lit pixels", lit(&pixels));
    assert!(lit(&pixels) < 640 * 360 / 2);
    assert!(pixels.iter().flatten().all(|v| v.is_finite()));
    frame(&gpu, &mut dancer, [1, 1]);
    frame(&gpu, &mut dancer, [0, 0]);
    frame(&gpu, &mut dancer, [300, 900]);
}

#[test]
fn quality_change_keeps_running() {
    let gpu = gpu();
    let mut dancer = Stardust::new(&gpu.device, 42, Quality::Medium).unwrap();
    for quality in [Quality::High, Quality::Low, Quality::Medium] {
        dancer.set_quality(&gpu.device, quality);
        dancer.update(&sound(0.5), 1.0 / 60.0);
        assert!(lit(&frame(&gpu, &mut dancer, [320, 180])) > 100);
    }
}

const DT: f32 = 1.0 / 60.0;
const HANDS: [[f32; 3]; 2] = [[0.5, 1.2, 0.0], [-0.5, 1.2, 0.0]];

fn run(show: &mut Show, features: AudioFeatures, seconds: f32) {
    for _ in 0..(seconds / DT).round() as usize {
        show.update(&features, DT, &HANDS);
    }
}

fn surge(show: &mut Show) {
    show.update(&AudioFeatures { surge: 0.8, ..sound(0.5) }, DT, &HANDS);
}

fn mean_height(particles: &[Particle]) -> f32 {
    particles.iter().map(|p| p.position[1]).sum::<f32>() / particles.len() as f32
}

#[test]
fn surge_scatters_and_reassembles() {
    let mut show = Show::new(1);
    run(&mut show, sound(0.5), 1.0);
    assert_eq!(show.scatter(), 0.0);
    surge(&mut show);
    run(&mut show, sound(0.5), 0.35);
    assert!(show.scatter() > 0.9, "{}", show.scatter());
    let whole = cloud(1, 1.0).1;
    let mut apart = whole.clone();
    show.apply(&mut apart);
    let moved = whole.iter().zip(&apart).filter(|(a, b)| a.position != b.position).count();
    assert!(moved > whole.len() * 9 / 10);
    assert!(apart.iter().all(|p| p.position[1] >= 0.0 && p.position.iter().all(|v| v.abs() < 4.0)));
    run(&mut show, sound(0.5), 2.2);
    assert_eq!(show.scatter(), 0.0);
}

#[test]
fn scatter_cooldown() {
    let mut show = Show::new(1);
    surge(&mut show);
    run(&mut show, sound(0.5), 5.0);
    surge(&mut show);
    run(&mut show, sound(0.5), 0.35);
    assert_eq!(show.scatter(), 0.0, "too soon");
    run(&mut show, sound(0.5), 11.0);
    surge(&mut show);
    run(&mut show, sound(0.5), 0.35);
    assert!(show.scatter() > 0.9);
}

#[test]
fn silence_settles_to_dust() {
    let silent = AudioFeatures { silent: true, ..Default::default() };
    let whole = cloud(1, 1.0).1;
    let mut show = Show::new(1);
    run(&mut show, sound(0.5), 1.0);
    run(&mut show, silent, 3.0);
    let mut dust = whole.clone();
    show.apply(&mut dust);
    assert!(mean_height(&dust) < 0.1 && mean_height(&whole) > 0.7, "{}", mean_height(&dust));
    // Packed into a small patch, the dust has to glow less or it burns white.
    assert!(dust.iter().zip(&whole).all(|(d, w)| d.shade < 0.35 * w.shade));
    run(&mut show, sound(0.5), 2.0);
    let mut risen = whole.clone();
    show.apply(&mut risen);
    assert!((mean_height(&risen) - mean_height(&whole)).abs() < 0.01);

    let motion = Motion::decode(MOTIONS[0]).unwrap();
    let mut dance = DanceState::new(vec![Clip::of(&motion)], 1);
    for _ in 0..180 {
        dance.update(&silent, DT);
    }
    assert_eq!(dance.speed(), 0.0);
}

#[test]
fn bass_swells_highs_spark() {
    let features = |bass, high| AudioFeatures { bass, high, ..Default::default() };
    let (mut quiet, mut loud) = (Show::new(1), Show::new(1));
    run(&mut quiet, features(0.1, 0.3), 1.0);
    run(&mut loud, features(0.9, 0.9), 1.0);
    assert!(loud.swell() > quiet.swell() + 0.15);
    assert_eq!(quiet.sparks(), 0);
    assert!(loud.sparks() > 20);
    run(&mut loud, features(0.9, 0.9), 60.0);
    assert!(loud.sparks() <= Show::MAX_SPARKS);
    run(&mut loud, features(0.1, 0.1), 2.0);
    assert_eq!(loud.sparks(), 0);
}

#[test]
fn works_on_opengl() {
    let gpu = gpu_on(wgpu::Backends::GL);
    let mut dancer = Stardust::new(&gpu.device, 42, Quality::Medium).unwrap();
    dancer.update(&sound(0.5), DT);
    assert!(lit(&frame(&gpu, &mut dancer, [320, 180])) > 100);
}

#[test]
fn dancer_stays_in_a_wide_frame() {
    let gpu = gpu();
    let mut dancer = Stardust::new(&gpu.device, 42, Quality::Medium).unwrap();
    let size = [320, 180];
    // Every clip, seen from all round: a minute of dancing.
    for step in 0..60 * 60 {
        dancer.update(&sound(0.5), DT);
        if step % 30 != 0 {
            continue;
        }
        let pixels = frame(&gpu, &mut dancer, size);
        let edge = pixels.iter().enumerate().filter(|(i, _)| {
            let row = i / size[0] as usize;
            !(2..size[1] as usize - 2).contains(&row)
        });
        // The floor is dim; anything this bright is the dancer.
        let cut = edge.filter(|(_, p)| p[0].max(p[2]) > 0.5).count();
        assert_eq!(cut, 0, "cut off after {:.1} s", step as f32 * DT);
    }
}

/// Flat squares repeat the same value from pixel to pixel; soft round dots do not.
#[test]
fn dots_are_soft_at_4k() {
    let gpu = gpu();
    let mut dancer = Stardust::new(&gpu.device, 42, Quality::Medium).unwrap();
    for _ in 0..60 {
        dancer.update(&sound(0.5), 1.0 / 60.0);
    }
    let pixels = frame(&gpu, &mut dancer, [3840, 2160]);
    let (mut same, mut all) = (0, 0);
    for (i, pair) in pixels.windows(2).enumerate() {
        if i % 3840 != 3839 && pair[0][0] + pair[0][1] + pair[0][2] > 0.05 {
            all += 1;
            same += usize::from(pair[0] == pair[1]);
        }
    }
    assert!(all > 10_000 && same * 3 < all, "{same} of {all}");
}
