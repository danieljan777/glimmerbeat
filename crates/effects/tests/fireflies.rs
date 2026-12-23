use glimmerbeat_analysis::AudioFeatures;
use glimmerbeat_effects::fireflies::{Fireflies, count};
use glimmerbeat_effects::sprites::{Scene, Sprite};
use glimmerbeat_effects::Quality;

const DT: f32 = 1.0 / 60.0;

fn sound() -> AudioFeatures {
    AudioFeatures { bass: 0.3, mid: 0.3, high: 0.0, loudness: 0.5, tone: 0.2, ..Default::default() }
}

fn silence() -> AudioFeatures {
    AudioFeatures { silent: true, ..Default::default() }
}

fn run(scene: &mut Fireflies, f: AudioFeatures, seconds: f32) {
    for _ in 0..(seconds / DT) as usize {
        scene.update(&f, DT);
    }
}

fn draw(scene: &Fireflies, aspect: f32) -> Vec<Sprite> {
    let mut out = Vec::new();
    scene.draw(aspect, &mut out);
    out
}

/// The bright cores: one per firefly.
fn bodies(list: &[Sprite]) -> Vec<Sprite> {
    list.iter().copied().filter(|s| s.soft == 0.35).collect()
}

fn bright(s: &Sprite) -> f32 {
    (s.color[0] + s.color[1] + s.color[2]) / 3.0
}

fn spread(list: &[Sprite]) -> f32 {
    let bodies = bodies(list);
    bodies.iter().map(|s| s.pos[0].hypot(s.pos[1] - 0.5)).sum::<f32>() / bodies.len() as f32
}

#[test]
fn count_follows_quality() {
    for quality in [Quality::Low, Quality::Medium, Quality::High] {
        let scene = Fireflies::new(1, quality);
        assert_eq!(draw(&scene, 1.7).len(), 3 * count(quality));
    }
    let mut scene = Fireflies::new(1, Quality::High);
    scene.set_quality(Quality::Low);
    assert_eq!(draw(&scene, 1.7).len(), 3 * count(Quality::Low));
}

#[test]
fn bass_pushes_the_swarm_out() {
    let mut scene = Fireflies::new(1, Quality::Medium);
    run(&mut scene, AudioFeatures { bass: 0.0, ..sound() }, 1.0);
    let calm = spread(&draw(&scene, 1.7));
    run(&mut scene, AudioFeatures { bass: 1.0, ..sound() }, 1.0);
    let pushed = spread(&draw(&scene, 1.7));
    assert!(pushed > calm * 1.2, "{calm} {pushed}");
}

#[test]
fn treble_makes_some_blink() {
    let flashing = |high: f32| {
        let mut scene = Fireflies::new(1, Quality::Medium);
        run(&mut scene, AudioFeatures { high, ..sound() }, 2.0);
        // Compare each with its own quiet self, so depth does not count as blinking.
        let now = bodies(&draw(&scene, 1.7));
        let mut quiet = Fireflies::new(1, Quality::Medium);
        run(&mut quiet, sound(), 2.0);
        now.iter().zip(bodies(&draw(&quiet, 1.7))).filter(|(a, b)| bright(a) > 2.0 * bright(b)).count()
    };
    assert!(flashing(1.0) >= 5, "{}", flashing(1.0));
    assert_eq!(flashing(0.0), 0);
}

#[test]
fn silence_from_the_start_still_glows_and_slows() {
    let travel = |f: AudioFeatures| {
        let mut scene = Fireflies::new(1, Quality::Medium);
        run(&mut scene, f, 4.0);
        let before = bodies(&draw(&scene, 1.7));
        run(&mut scene, f, 1.0);
        let after = bodies(&draw(&scene, 1.7));
        // The middle value, so a firefly that wrapped round does not count.
        let mut moved: Vec<f32> = before
            .iter()
            .zip(&after)
            .map(|(a, b)| (a.pos[0] - b.pos[0]).hypot(a.pos[1] - b.pos[1]))
            .collect();
        moved.sort_by(f32::total_cmp);
        assert!(after.iter().all(|s| bright(s) > 0.01), "they still glow");
        moved[moved.len() / 2]
    };
    let (with_sound, in_silence) = (travel(sound()), travel(silence()));
    assert!(in_silence > 0.0 && in_silence <= 0.4 * with_sound, "{in_silence} {with_sound}");
}

#[test]
fn fills_any_window() {
    for aspect in [0.5, 3.0] {
        let mut scene = Fireflies::new(1, Quality::Medium);
        run(&mut scene, sound(), 5.0);
        let list = bodies(&draw(&scene, aspect));
        let half = aspect / 2.0;
        assert!(list.iter().all(|s| s.pos[0].abs() <= half + 0.05 && (-0.05..=1.05).contains(&s.pos[1])));
        assert!(list.iter().any(|s| s.pos[0] < -half * 0.5) && list.iter().any(|s| s.pos[0] > half * 0.5));
    }
}

#[test]
fn hours_stay_bounded() {
    let mut scene = Fireflies::new(1, Quality::Medium);
    for step in 0..108_000 {
        let beat = if step % 5 == 0 { 1.0 } else { 0.0 };
        scene.update(&AudioFeatures { beat, bass: 1.0, high: 1.0, ..sound() }, 0.1);
    }
    let list = draw(&scene, 1.7);
    assert_eq!(list.len(), 3 * count(Quality::Medium));
    assert!(list.iter().all(|s| s.pos.iter().chain(&s.color).all(|v| v.is_finite())));
    assert!(bodies(&list).iter().all(|s| s.pos[0].abs() <= 0.9 && (-0.05..=1.05).contains(&s.pos[1])));
}

#[test]
fn same_seed_same_swarm() {
    let make = |seed| {
        let mut scene = Fireflies::new(seed, Quality::Low);
        run(&mut scene, AudioFeatures { high: 1.0, ..sound() }, 2.0);
        draw(&scene, 1.7)
    };
    assert_eq!(make(3), make(3));
    assert_ne!(make(3), make(4));
}

/// Treble as the analyzer reports it on real music: rarely above 0.25.
#[test]
fn real_treble_makes_some_blink() {
    let now = |high: f32| {
        let mut scene = Fireflies::new(1, Quality::Medium);
        run(&mut scene, AudioFeatures { high, ..sound() }, 2.0);
        bodies(&draw(&scene, 1.7))
    };
    let flashing = now(0.2).iter().zip(now(0.02)).filter(|(a, b)| bright(a) > 1.5 * bright(b)).count();
    assert!(flashing >= 5, "{flashing}");
}

#[test]
fn the_swarm_gathers_in_silence() {
    let mut scene = Fireflies::new(1, Quality::Medium);
    run(&mut scene, sound(), 3.0);
    let out = spread(&draw(&scene, 1.7));
    run(&mut scene, silence(), 6.0);
    let gathered = spread(&draw(&scene, 1.7));
    assert!(gathered < 0.8 * out, "{out} {gathered}");
}
