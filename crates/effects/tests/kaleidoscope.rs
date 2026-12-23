use glimmerbeat_analysis::AudioFeatures;
use glimmerbeat_effects::kaleidoscope::Kaleidoscope;
use glimmerbeat_effects::sprites::{Scene, Sprite};
use glimmerbeat_effects::Quality;
use std::f32::consts::TAU;

const DT: f32 = 1.0 / 60.0;

fn sound() -> AudioFeatures {
    AudioFeatures { bass: 0.0, mid: 0.0, high: 0.0, loudness: 0.5, tone: 0.2, ..Default::default() }
}

fn silence() -> AudioFeatures {
    AudioFeatures { silent: true, ..Default::default() }
}

fn run(scene: &mut Kaleidoscope, f: AudioFeatures, seconds: f32) {
    for _ in 0..(seconds / DT).round() as usize {
        scene.update(&f, DT);
    }
}

fn after(f: AudioFeatures, seconds: f32) -> Vec<Sprite> {
    let mut scene = Kaleidoscope::new(1, Quality::Low);
    run(&mut scene, f, seconds);
    draw(&scene)
}

fn draw(scene: &Kaleidoscope) -> Vec<Sprite> {
    let mut out = Vec::new();
    scene.draw(1.7, &mut out);
    out
}

fn mean(list: &[Sprite], of: impl Fn(&Sprite) -> f32) -> f32 {
    list.iter().map(of).sum::<f32>() / list.len() as f32
}

fn radius(s: &Sprite) -> f32 {
    s.pos[0].hypot(s.pos[1] - 0.5)
}

fn light(s: &Sprite) -> f32 {
    s.color[0] + s.color[1] + s.color[2]
}

fn travel(a: &[Sprite], b: &[Sprite]) -> f32 {
    a.iter().zip(b).map(|(a, b)| (a.pos[0] - b.pos[0]).hypot(a.pos[1] - b.pos[1])).sum::<f32>() / a.len() as f32
}

#[test]
fn pattern_is_symmetric() {
    let mut scene = Kaleidoscope::new(1, Quality::Low);
    run(&mut scene, sound(), 3.0);
    let list = draw(&scene);
    let angle = TAU / scene.sectors() as f32;
    let there = |x: f32, y: f32| list.iter().any(|s| (s.pos[0] - x).hypot(s.pos[1] - 0.5 - y) < 1e-3);
    for s in list.iter().step_by(37) {
        let (x, y) = (s.pos[0], s.pos[1] - 0.5);
        assert!(there(x * angle.cos() - y * angle.sin(), x * angle.sin() + y * angle.cos()), "turned");
        assert!(there(x, -y), "mirrored");
    }
}

#[test]
fn bass_opens_it() {
    let calm = mean(&after(sound(), 2.0), radius);
    let open = mean(&after(AudioFeatures { bass: 1.0, ..sound() }, 2.0), radius);
    assert!(open > 1.2 * calm, "{calm} {open}");
}

#[test]
fn mid_changes_it_faster() {
    let moved = |mid: f32| {
        let f = AudioFeatures { mid, ..sound() };
        travel(&after(f, 2.0), &after(f, 2.5))
    };
    assert!(moved(1.0) > 2.0 * moved(0.0), "{} {}", moved(0.0), moved(1.0));
}

#[test]
fn treble_shifts_colour() {
    let (plain, bright) = (after(sound(), 2.0), after(AudioFeatures { high: 1.0, ..sound() }, 2.0));
    let apart = plain.iter().zip(&bright).filter(|(a, b)| (0..3).any(|i| (a.color[i] - b.color[i]).abs() > 0.05)).count();
    assert!(apart * 2 > plain.len(), "{apart}/{}", plain.len());
}

#[test]
fn sectors_change_on_a_beat_after_twenty_seconds() {
    let beat = AudioFeatures { beat: 1.0, ..sound() };
    let mut scene = Kaleidoscope::new(1, Quality::Low);
    let first = scene.sectors();
    run(&mut scene, beat, 19.0);
    assert_eq!(scene.sectors(), first);
    run(&mut scene, beat, 2.0);
    let second = scene.sectors();
    assert!(second != first && [6, 8, 10, 12].contains(&second));
    // Without a beat it stays, however long.
    run(&mut scene, sound(), 60.0);
    assert_eq!(scene.sectors(), second);
}

#[test]
fn silence_almost_still_and_dim_but_visible() {
    let (quiet, later) = (after(silence(), 5.0), after(silence(), 5.5));
    assert!(quiet.iter().filter(|s| light(s) > 0.02).count() > 100);
    assert!(mean(&quiet, light) < 0.7 * mean(&after(sound(), 5.0), light));
    assert!(travel(&quiet, &later) < 0.3 * travel(&after(sound(), 5.0), &after(sound(), 5.5)));
}

#[test]
fn hours_stay_bounded() {
    let mut scene = Kaleidoscope::new(1, Quality::Low);
    for step in 0..108_000 {
        let beat = if step % 5 == 0 { 1.0 } else { 0.0 };
        scene.update(&AudioFeatures { beat, bass: 1.0, mid: 1.0, high: 1.0, ..sound() }, 0.1);
    }
    run(&mut scene, sound(), 2.0);
    let list = draw(&scene);
    // 200 points, four squares a thread, two images in each wedge.
    assert_eq!(list.len(), 200 * 4 * 2 * scene.sectors() as usize);
    assert!(list.iter().all(|s| s.pos.iter().chain(&s.color).all(|v| v.is_finite()) && radius(s) < 2.0));
}

#[test]
fn fills_wide_and_tall_windows() {
    for aspect in [0.5, 16.0 / 9.0, 32.0 / 9.0] {
        let mut scene = Kaleidoscope::new(1, Quality::Medium);
        run(&mut scene, AudioFeatures { bass: 0.3, ..sound() }, 3.0);
        let mut list = Vec::new();
        scene.draw(aspect, &mut list);
        let half = aspect / 2.0;
        assert!(list.iter().any(|s| s.pos[0].abs() > 0.85 * half && s.pos[0].abs() <= half), "{aspect}");
        assert!(list.iter().any(|s| s.pos[1] > 0.9) && list.iter().any(|s| s.pos[1] < 0.1), "{aspect}");
    }
}
