use glimmerbeat_analysis::AudioFeatures;
use glimmerbeat_effects::fireworks::{Fireworks, MAX_BURSTS};
use glimmerbeat_effects::sprites::{Scene, Sprite};
use glimmerbeat_effects::Quality;

const DT: f32 = 1.0 / 60.0;

fn sound() -> AudioFeatures {
    AudioFeatures { bass: 0.3, mid: 0.3, loudness: 0.5, tone: 0.2, ..Default::default() }
}

fn silence() -> AudioFeatures {
    AudioFeatures { silent: true, ..Default::default() }
}

fn run(scene: &mut Fireworks, f: AudioFeatures, seconds: f32) {
    for _ in 0..(seconds / DT).round() as usize {
        scene.update(&f, DT);
    }
}

fn draw(scene: &Fireworks, aspect: f32) -> Vec<Sprite> {
    let mut out = Vec::new();
    scene.draw(aspect, &mut out);
    out
}

/// What the scene shows without any firework: the glow and the hills.
fn empty(aspect: f32) -> Vec<Sprite> {
    draw(&Fireworks::new(1, Quality::Medium), aspect)
}

/// Clean-edged shapes that add light: sparks and rocket trails.
fn sparks(list: &[Sprite]) -> Vec<Sprite> {
    list.iter().copied().filter(|s| s.soft < 1.0 && s.color[3] == 0.0).collect()
}

fn burst(beat: f32) -> Fireworks {
    let mut scene = Fireworks::new(1, Quality::Medium);
    scene.update(&AudioFeatures { beat, ..sound() }, DT);
    scene
}

#[test]
fn strong_beat_bursts_at_once() {
    assert_eq!(burst(1.0).bursts(), 1);
    assert_eq!(burst(0.3).bursts(), 0);
    assert!(!sparks(&draw(&burst(1.0), 1.7)).is_empty());
}

#[test]
fn stronger_beat_bigger_burst() {
    let after = |beat: f32| {
        let mut scene = burst(beat);
        run(&mut scene, sound(), 0.5);
        let list = sparks(&draw(&scene, 1.7));
        let n = list.len() as f32;
        let middle = list.iter().fold([0.0; 2], |m, s| [m[0] + s.pos[0] / n, m[1] + s.pos[1] / n]);
        let spread = list.iter().map(|s| (s.pos[0] - middle[0]).hypot(s.pos[1] - middle[1])).sum::<f32>() / n;
        (list.len(), spread)
    };
    let (small, big) = (after(0.5), after(1.0));
    assert!(big.0 > small.0 && big.1 > small.1 * 1.2, "{small:?} {big:?}");
}

#[test]
fn never_more_than_eight() {
    let mut scene = Fireworks::new(1, Quality::Medium);
    let mut most = 0;
    for _ in 0..3600 {
        scene.update(&AudioFeatures { beat: 1.0, surge: 1.0, ..sound() }, DT);
        most = most.max(scene.bursts());
    }
    assert!((5..=MAX_BURSTS).contains(&most), "{most}");
}

#[test]
fn burns_out_in_silence() {
    let mut scene = burst(1.0);
    run(&mut scene, silence(), 3.0);
    assert_eq!(scene.bursts(), 0);
    assert_eq!(draw(&scene, 1.7), empty(1.7));
    run(&mut scene, silence(), 20.0);
    assert_eq!(scene.bursts(), 0);
}

#[test]
fn music_without_beats_still_has_bursts() {
    let mut scene = Fireworks::new(1, Quality::Medium);
    let (mut seen, mut last) = (0, 0);
    for _ in 0..1200 {
        scene.update(&sound(), DT);
        seen += scene.bursts().saturating_sub(last);
        last = scene.bursts();
    }
    assert!(seen >= 4, "{seen}");
}

#[test]
fn bursts_stay_in_the_window() {
    for aspect in [0.5, 3.0] {
        for seed in 0..40 {
            let mut scene = Fireworks::new(seed, Quality::Low);
            scene.update(&AudioFeatures { beat: 1.0, ..sound() }, DT);
            let list = sparks(&draw(&scene, aspect));
            let n = list.len() as f32;
            let x = list.iter().map(|s| s.pos[0] / n).sum::<f32>();
            assert!(x.abs() <= aspect * 0.45, "{aspect} {x}");
            run(&mut scene, sound(), 0.8);
            let list = sparks(&draw(&scene, aspect));
            let inside = list.iter().filter(|s| s.pos[0].abs() <= aspect / 2.0 && s.pos[1] <= 1.0).count();
            assert!(inside * 10 >= list.len() * 9, "{aspect} {inside}/{}", list.len());
        }
    }
}

#[test]
fn surge_is_a_salvo() {
    let mut scene = Fireworks::new(1, Quality::Medium);
    scene.update(&AudioFeatures { surge: 1.0, ..sound() }, DT);
    assert_eq!(scene.bursts(), 5);
}

/// Real kicks often come out around 0.4.
#[test]
fn a_moderate_beat_bursts() {
    assert_eq!(burst(0.4).bursts(), 1);
}
