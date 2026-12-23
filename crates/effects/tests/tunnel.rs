use glimmerbeat_analysis::AudioFeatures;
use glimmerbeat_effects::sprites::{Scene, Sprite};
use glimmerbeat_effects::tunnel::Tunnel;
use glimmerbeat_effects::Quality;

const DT: f32 = 1.0 / 60.0;

fn sound() -> AudioFeatures {
    AudioFeatures { bass: 0.0, mid: 0.3, loudness: 0.5, tone: 0.2, ..Default::default() }
}

fn silence() -> AudioFeatures {
    AudioFeatures { silent: true, ..Default::default() }
}

fn run(scene: &mut Tunnel, f: AudioFeatures, seconds: f32) {
    for _ in 0..(seconds / DT).round() as usize {
        scene.update(&f, DT);
    }
}

fn flown(f: AudioFeatures) -> Tunnel {
    let mut scene = Tunnel::new(1, Quality::Medium);
    run(&mut scene, f, 6.0);
    scene
}

fn draw(scene: &Tunnel, aspect: f32) -> Vec<Sprite> {
    let mut out = Vec::new();
    scene.draw(aspect, &mut out);
    out
}

fn mean(list: &[Sprite], of: impl Fn(&Sprite) -> f32) -> f32 {
    list.iter().map(of).sum::<f32>() / list.len() as f32
}

fn light(s: &Sprite) -> f32 {
    s.color[0] + s.color[1] + s.color[2]
}

#[test]
fn rings_come_towards_you() {
    let mut scene = flown(sound());
    let mut before: Vec<f32> = scene.depths().collect();
    scene.update(&sound(), DT);
    let mut after: Vec<f32> = scene.depths().collect();
    before.sort_by(f32::total_cmp);
    after.sort_by(f32::total_cmp);
    assert!(before.iter().zip(&after).filter(|(b, a)| a < b).count() >= before.len() - 1);
}

#[test]
fn tempo_sets_the_speed() {
    assert!((flown(AudioFeatures { tempo: 120.0, ..sound() }).speed() - 2.0).abs() < 0.05);
    assert!((flown(sound()).speed() - 0.6).abs() < 0.05);
    assert!((flown(silence()).speed() - 0.25).abs() < 0.05);
}

#[test]
fn bass_widens() {
    let size = |bass: f32| mean(&draw(&flown(AudioFeatures { bass, ..sound() }), 1.7), |s| s.size);
    assert!(size(1.0) >= 1.8 * size(0.0), "{} {}", size(0.0), size(1.0));
}

#[test]
fn a_beat_brightens() {
    let mut scene = flown(sound());
    let calm = mean(&draw(&scene, 1.7), light);
    scene.update(&AudioFeatures { beat: 1.0, ..sound() }, DT);
    let beaten = mean(&draw(&scene, 1.7), light);
    assert!(beaten > 1.3 * calm, "{calm} {beaten}");
    run(&mut scene, sound(), 1.0);
    assert!(mean(&draw(&scene, 1.7), light) < 1.1 * calm);
}

#[test]
fn silent_start_still_flies() {
    let mut scene = flown(silence());
    let list = draw(&scene, 1.7);
    assert!(list.iter().filter(|s| light(s) > 0.02).count() > 100);
    let before: Vec<f32> = scene.depths().collect();
    scene.update(&silence(), DT);
    assert!(scene.depths().zip(before).any(|(a, b)| a < b));
}

#[test]
fn hours_stay_bounded() {
    let mut scene = Tunnel::new(1, Quality::Medium);
    let count = draw(&scene, 1.7).len();
    for step in 0..108_000 {
        let beat = if step % 5 == 0 { 1.0 } else { 0.0 };
        scene.update(&AudioFeatures { beat, bass: 1.0, tempo: 200.0, ..sound() }, 0.1);
    }
    let list = draw(&scene, 1.7);
    assert_eq!(list.len(), count);
    assert!(list.iter().all(|s| s.pos.iter().chain(&s.color).all(|v| v.is_finite() && v.abs() < 20.0)));
}

#[test]
fn fills_wide_and_tall_windows() {
    for aspect in [0.5, 3.0] {
        let list = draw(&flown(sound()), aspect);
        let half = aspect / 2.0;
        let seen = |x: fn(f32) -> bool, y: fn(f32) -> bool| {
            list.iter().any(|s| s.pos[0].abs() <= half && x(s.pos[0]) && y(s.pos[1]) && (0.0..=1.0).contains(&s.pos[1]))
        };
        assert!(seen(|x| x < 0.0, |y| y > 0.8) && seen(|x| x > 0.0, |y| y < 0.2), "{aspect}");
        assert!(list.iter().any(|s| s.pos[0].abs() > half * 0.8 && s.pos[0].abs() <= half), "{aspect}");
    }
}
