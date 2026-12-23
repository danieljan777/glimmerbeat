use glimmerbeat_analysis::AudioFeatures;
use glimmerbeat_effects::ripples::{HORIZON, Ripples, max_rings};
use glimmerbeat_effects::sprites::{Scene, Sprite};
use glimmerbeat_effects::Quality;

const DT: f32 = 1.0 / 60.0;

fn sound() -> AudioFeatures {
    AudioFeatures { bass: 0.3, mid: 0.3, loudness: 0.5, tone: 0.2, ..Default::default() }
}

fn silence() -> AudioFeatures {
    AudioFeatures { silent: true, ..Default::default() }
}

fn run(scene: &mut Ripples, f: AudioFeatures, seconds: f32) {
    for _ in 0..(seconds / DT).round() as usize {
        scene.update(&f, DT);
    }
}

fn draw(scene: &Ripples, aspect: f32) -> Vec<Sprite> {
    let mut out = Vec::new();
    scene.draw(aspect, &mut out);
    out
}

/// The clean-edged strokes: the water's rings and drops.
fn water(scene: &Ripples, aspect: f32) -> Vec<Sprite> {
    draw(scene, aspect).into_iter().filter(|s| s.soft == 0.0).collect()
}

/// How far apart the widest ring's squares are.
fn widest(list: &[Sprite]) -> f32 {
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    for s in list {
        low = low.min(s.pos[0]).min(s.to[0]);
        high = high.max(s.pos[0]).max(s.to[0]);
    }
    high - low
}

#[test]
fn a_beat_makes_a_big_ring() {
    let after = |beat: f32| {
        let mut scene = Ripples::new(1, Quality::Medium);
        scene.update(&AudioFeatures { beat, bass: 1.0, silent: true, ..Default::default() }, DT);
        run(&mut scene, silence(), 1.0);
        widest(&water(&scene, 1.7))
    };
    let (drop, ring) = (after(0.0), after(1.0));
    assert!(ring > 2.0 * drop, "{drop} {ring}");
}

#[test]
fn treble_brings_more_drops() {
    let rings = |high: f32| {
        let mut scene = Ripples::new(1, Quality::Medium);
        run(&mut scene, AudioFeatures { high, ..sound() }, 3.0);
        scene.rings()
    };
    assert!(rings(1.0) > 2 * rings(0.0), "{} {}", rings(1.0), rings(0.0));
    assert!(rings(0.0) >= 2, "music without beats still rains");
}

#[test]
fn silence_keeps_one_slow_drop() {
    let mut scene = Ripples::new(1, Quality::Medium);
    for _ in 0..1800 {
        scene.update(&silence(), DT);
        assert!(scene.rings() <= 2);
    }
    run(&mut scene, silence(), 0.1);
    assert!(scene.rings() <= 2);
    let mut seen = false;
    for _ in 0..200 {
        scene.update(&silence(), DT);
        seen |= scene.rings() >= 1;
    }
    assert!(seen);
}

#[test]
fn rings_are_capped() {
    for quality in [Quality::Low, Quality::Medium, Quality::High] {
        let mut scene = Ripples::new(1, quality);
        for _ in 0..1200 {
            scene.update(&AudioFeatures { beat: 1.0, high: 1.0, ..sound() }, DT);
            assert!(scene.rings() <= max_rings(quality));
        }
        assert_eq!(scene.rings(), max_rings(quality));
    }
}

#[test]
fn rings_stay_below_the_horizon() {
    let mut scene = Ripples::new(1, Quality::Medium);
    for step in 0..600 {
        let beat = if step % 30 == 0 { 1.0 } else { 0.0 };
        scene.update(&AudioFeatures { beat, bass: 1.0, high: 1.0, ..sound() }, DT);
        assert!(water(&scene, 1.7).iter().all(|s| s.pos[1] <= HORIZON));
    }
}

#[test]
fn water_fills_any_window() {
    for aspect in [0.5, 3.0] {
        let mut scene = Ripples::new(1, Quality::Medium);
        run(&mut scene, AudioFeatures { high: 1.0, ..sound() }, 10.0);
        let list = water(&scene, aspect);
        let half = aspect / 2.0;
        assert!(list.iter().any(|s| s.pos[0] < -half * 0.5) && list.iter().any(|s| s.pos[0] > half * 0.5));
    }
}

#[test]
fn real_treble_brings_more_drops() {
    let rings = |high: f32| {
        let mut scene = Ripples::new(1, Quality::Medium);
        run(&mut scene, AudioFeatures { high, ..sound() }, 3.0);
        scene.rings()
    };
    assert!(rings(0.2) > 2 * rings(0.02), "{} {}", rings(0.2), rings(0.02));
}

#[test]
fn a_growing_ring_keeps_its_points() {
    let mut scene = Ripples::new(1, Quality::Medium);
    scene.update(&AudioFeatures { beat: 1.0, bass: 1.0, silent: true, ..Default::default() }, DT);
    // The first silent drop has come and gone; only the big ring is left.
    run(&mut scene, silence(), 2.0);
    let early = water(&scene, 1.7).len();
    run(&mut scene, silence(), 0.6);
    assert_eq!(scene.rings(), 1);
    assert_eq!(water(&scene, 1.7).len(), early);
}
