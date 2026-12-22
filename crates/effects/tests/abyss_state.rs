use glimmerbeat_analysis::AudioFeatures;
use glimmerbeat_effects::abyss::AbyssState;

const DT: f32 = 1.0 / 60.0;

fn sound(bass: f32) -> AudioFeatures {
    AudioFeatures { bass, mid: 0.5, high: 0.5, loudness: bass, tone: 0.5, ..Default::default() }
}

fn run(s: &mut AbyssState, f: AudioFeatures, seconds: f32) {
    for _ in 0..(seconds * 60.0).round() as usize {
        s.update(&f, DT);
    }
}

#[test]
fn ring_count_is_stable() {
    let mut s = AbyssState::new(1);
    run(&mut s, sound(0.5), 20.0);
    assert!((80..=83).contains(&s.rings().len()), "{}", s.rings().len());
}

#[test]
fn ring_remembers_birth() {
    let mut s = AbyssState::new(1);
    run(&mut s, sound(1.0), 1.0);
    let before = s.rings().len();
    run(&mut s, sound(0.0), 1.0);
    assert_eq!(s.rings().iter().filter(|r| r.bass == 1.0).count(), before);
}

#[test]
fn silence_makes_quiet_rings() {
    let mut s = AbyssState::new(1);
    run(&mut s, AudioFeatures { silent: true, ..Default::default() }, 1.0);
    assert!(!s.rings().is_empty() && s.rings().iter().all(|r| r.quiet));
}

#[test]
fn beat_pinches_and_relaxes() {
    let mut s = AbyssState::new(1);
    s.update(&AudioFeatures { beat: 0.8, ..sound(0.8) }, DT);
    assert!(s.pinch() >= 0.35, "{}", s.pinch());
    run(&mut s, sound(0.5), 2.0);
    assert!(s.pinch() < 0.05, "{}", s.pinch());
}

fn surge() -> AudioFeatures {
    AudioFeatures { surge: 1.0, ..sound(0.8) }
}

#[test]
fn surge_reverses_direction() {
    let mut s = AbyssState::new(1);
    let start = s.direction().signum();
    s.update(&surge(), DT);
    run(&mut s, sound(0.5), 1.5);
    assert_eq!(s.direction().signum(), -start);
}

#[test]
fn reversal_has_cooldown() {
    let mut s = AbyssState::new(1);
    let start = s.direction().signum();
    s.update(&surge(), DT);
    run(&mut s, sound(0.5), 5.0);
    s.update(&surge(), DT);
    run(&mut s, sound(0.5), 2.0);
    assert_eq!(s.direction().signum(), -start);
    run(&mut s, sound(0.5), 2.0);
    s.update(&surge(), DT);
    run(&mut s, sound(0.5), 1.5);
    assert_eq!(s.direction().signum(), start);
}

#[test]
fn long_pause_no_burst() {
    let mut s = AbyssState::new(1);
    run(&mut s, sound(0.5), 2.0);
    let before = s.rings().len();
    s.update(&sound(0.5), 3600.0);
    assert!(s.rings().len() <= before + 1);
}

#[test]
fn same_seed_same_result() {
    let (mut a, mut b) = (AbyssState::new(7), AbyssState::new(7));
    run(&mut a, sound(0.7), 3.0);
    run(&mut b, sound(0.7), 3.0);
    assert_eq!(a.rings(), b.rings());
}
