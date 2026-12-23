use glimmerbeat_analysis::AudioFeatures;
use glimmerbeat_effects::stardust::{Clip, DanceState, MOTIONS, Motion};

const DT: f32 = 1.0 / 60.0;

/// Clips with a step every `gap` seconds.
fn clips(gap: f32) -> Vec<Clip> {
    let steps: Vec<f32> = (1..).map(|i| i as f32 * gap).take_while(|&s| s < 12.0).collect();
    vec![Clip { duration: 12.0, steps: steps.clone() }, Clip { duration: 12.0, steps }]
}

fn music(tempo: f32, t: f32) -> AudioFeatures {
    AudioFeatures { tempo, beat_phase: (t * tempo / 60.0).fract(), ..Default::default() }
}

fn off_beat(dance: &DanceState, clips: &[Clip]) -> f32 {
    clips[dance.clip()].steps.iter().map(|s| (s - dance.time()).abs()).fold(f32::MAX, f32::min) / dance.speed()
}

/// Share of the beats after `settle` seconds that have a step within 80 ms.
fn landed(clips: Vec<Clip>, tempo: f32, settle: f32) -> f32 {
    let mut dance = DanceState::new(clips.clone(), 3);
    let (mut beats, mut hits, mut before) = (0, 0, 0.0);
    for frame in 0..(90.0 / DT) as usize {
        let t = frame as f32 * DT;
        let f = music(tempo, t);
        dance.update(&f, DT);
        if f.beat_phase < before && t > settle && dance.blend().is_none() {
            beats += 1;
            hits += usize::from(off_beat(&dance, &clips) <= 0.08);
        }
        before = f.beat_phase;
    }
    hits as f32 / beats as f32
}

#[test]
fn unknown_tempo_plays_naturally() {
    let mut dance = DanceState::new(clips(0.45), 1);
    for _ in 0..300 {
        dance.update(&AudioFeatures::default(), DT);
        assert_eq!(dance.speed(), 1.0);
    }
    assert!((dance.time() - 5.0).abs() < 0.05);
}

#[test]
fn speed_stays_in_range() {
    for tempo in [0.0, 40.0, 70.0, 120.0, 180.0, 400.0] {
        let mut dance = DanceState::new(clips(0.45), 1);
        for frame in 0..3000 {
            dance.update(&music(tempo, frame as f32 * DT), DT);
            assert!((0.75..=1.35).contains(&dance.speed()), "{tempo}: {}", dance.speed());
        }
    }
}

#[test]
fn steps_land_on_beats() {
    // Steps 0.45 s apart, beats 0.5 s apart: the dancer has to slow to 0.9.
    let share = landed(clips(0.45), 120.0, 8.0);
    assert!(share >= 0.9, "{share}");
}

#[test]
fn bundled_clips_mostly_land() {
    let clips: Vec<Clip> = MOTIONS.iter().map(|m| Clip::of(&Motion::decode(m).unwrap())).collect();
    for tempo in [96.0, 120.0, 140.0] {
        let share = landed(clips.clone(), tempo, 8.0);
        eprintln!("{tempo} BPM: {share:.2}");
        assert!(share >= 0.6, "{tempo} BPM: {share}");
    }
}

#[test]
fn tempo_jitter_is_smoothed() {
    let mut dance = DanceState::new(clips(0.45), 1);
    let mut speeds = Vec::new();
    for frame in 0..1200 {
        // The beat itself is steady at 120; only the reading wobbles.
        let mut f = music(120.0, frame as f32 * DT);
        f.tempo = if frame % 2 == 0 { 100.0 } else { 140.0 };
        dance.update(&f, DT);
        speeds.push(dance.speed());
    }
    // The first two seconds are spent catching the rhythm.
    assert!(speeds[120..].windows(61).all(|w| (w[60] - w[0]).abs() <= 0.5 + 1e-3));
    assert!(speeds.windows(2).all(|w| (w[1] - w[0]).abs() <= 1.5 * DT + 1e-4));
}

#[test]
fn clip_changes_on_beat_with_blend() {
    let mut dance = DanceState::new(clips(0.45), 1);
    let mut before = 0.0;
    for frame in 0..3000 {
        let f = music(120.0, frame as f32 * DT);
        let old = dance.clip();
        dance.update(&f, DT);
        if dance.clip() != old {
            assert!(f.beat_phase < before, "changed between beats, phase {}", f.beat_phase);
            let (from, _, weight) = dance.blend().expect("a blend follows the change");
            assert_eq!(from, old);
            assert!(weight > 0.9);
            return;
        }
        before = f.beat_phase;
    }
    panic!("the clip never changed");
}

#[test]
fn blend_fades_out() {
    let mut dance = DanceState::new(clips(0.45), 1);
    while dance.blend().is_none() {
        dance.update(&AudioFeatures::default(), DT);
    }
    for _ in 0..60 {
        dance.update(&AudioFeatures::default(), DT);
    }
    assert!(dance.blend().is_none());
}

#[test]
fn resume_does_not_jump() {
    let mut dance = DanceState::new(clips(0.45), 1);
    dance.update(&music(120.0, 0.0), DT);
    let before = dance.time();
    dance.update(&music(120.0, 60.0), 60.0);
    assert!(dance.time() - before <= 0.1 * 1.35 + 1e-4);
}

#[test]
fn hours_keep_precision() {
    let mut dance = DanceState::new(clips(0.45), 1);
    for _ in 0..1_000_000 {
        dance.update(&AudioFeatures::default(), DT);
    }
    while dance.time() > 8.0 {
        dance.update(&AudioFeatures::default(), DT);
    }
    let before = dance.time();
    dance.update(&AudioFeatures::default(), DT);
    assert!(((dance.time() - before) / DT - 1.0).abs() < 0.01);
}

#[test]
fn step_two_beats_away_is_not_rushed() {
    // A step every second at 120 BPM: every other beat has one, at natural speed.
    let mut dance = DanceState::new(clips(1.0), 1);
    for frame in 0..480 {
        dance.update(&music(120.0, frame as f32 * DT), DT);
        if frame > 180 {
            assert!((dance.speed() - 1.0).abs() < 0.08, "speed {} at {:.1} s", dance.speed(), dance.time());
        }
    }
}
