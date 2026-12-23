use glimmerbeat_analysis::{Analyzer, AudioFeatures};
use std::f32::consts::TAU;

const RATE: u32 = 48_000;

/// Feeds `seconds` of signal at `fps` updates a second and returns every frame.
fn run(fps: u32, seconds: f32, signal: impl Fn(usize) -> f32) -> Vec<(f32, AudioFeatures)> {
    let mut analyzer = Analyzer::new(RATE);
    let per_frame = (RATE / fps) as usize;
    let mut n = 0;
    (0..(seconds * fps as f32) as usize)
        .map(|_| {
            let block: Vec<f32> = (n..n + per_frame).map(&signal).collect();
            n += per_frame;
            analyzer.push(&block);
            (n as f32 / RATE as f32, analyzer.update(1.0 / fps as f32))
        })
        .collect()
}

/// 60 Hz bursts of 80 ms, one per beat.
fn metronome(bpm: f32) -> impl Fn(usize) -> f32 {
    move |n| {
        let t = n as f32 / RATE as f32;
        if t % (60.0 / bpm) < 0.08 { 0.8 * (TAU * 60.0 * t).sin() } else { 0.0 }
    }
}

fn check(fps: u32, bpm: f32) {
    let tempo = run(fps, 12.0, metronome(bpm)).last().unwrap().1.tempo;
    assert!((tempo - bpm).abs() / bpm <= 0.03, "{bpm} BPM at {fps} fps read as {tempo}");
}

#[test]
fn metronome_90_120_150() {
    for bpm in [90.0, 120.0, 150.0] {
        check(60, bpm);
    }
}

#[test]
fn tempo_independent_of_frame_rate() {
    check(30, 120.0);
    check(144, 120.0);
}

#[test]
fn silence_has_no_tempo() {
    assert!(run(60, 12.0, |_| 0.0).iter().all(|(_, f)| f.tempo == 0.0));
}

#[test]
fn noise_has_no_tempo() {
    // A small deterministic generator: steady loudness, no rhythm.
    let noise = |n: usize| {
        let x = (n as u64).wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let x = (x ^ (x >> 29)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        ((x >> 40) as f32 / (1u32 << 23) as f32 - 1.0) * 0.3
    };
    let frames = run(60, 12.0, noise);
    let claimed = frames.iter().filter(|(_, f)| f.tempo != 0.0).count();
    assert_eq!(claimed, 0);
}

#[test]
fn phase_wraps_on_beats() {
    let frames = run(60, 14.0, metronome(120.0));
    // The first frame that contains the start of each late beat.
    for beat in [20, 22, 24, 26] {
        let at = beat as f32 * 0.5;
        let (_, f) = frames.iter().find(|(t, _)| *t >= at + 0.015).unwrap();
        assert!(f.beat_phase < 0.15 || f.beat_phase > 0.85, "beat at {at}: phase {}", f.beat_phase);
    }
}

#[test]
fn long_silence_forgets_the_tempo() {
    let beats = metronome(120.0);
    let frames = run(60, 16.0, |n| if n < 12 * RATE as usize { beats(n) } else { 0.0 });
    assert_eq!(frames.last().unwrap().1.tempo, 0.0);
}

fn sine(hz: f32, n: usize) -> f32 {
    (TAU * hz * (n as f32 / RATE as f32)).sin()
}

fn hiss(n: usize) -> f32 {
    let x = (n as u64).wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let x = (x ^ (x >> 29)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    (x >> 40) as f32 / (1u32 << 23) as f32 - 1.0
}

/// Share of a minute of this signal during which a tempo is claimed.
fn claimed(signal: impl Fn(usize) -> f32) -> f32 {
    let frames = run(60, 60.0, signal);
    frames.iter().filter(|(_, f)| f.tempo != 0.0).count() as f32 / frames.len() as f32
}

fn chord(root: f32, n: usize) -> f32 {
    0.15 * (sine(root, n) + sine(root * 2.0, n) + sine(root * 3.0, n))
}

#[test]
fn held_chord_has_no_tempo() {
    let share = claimed(|n| chord(55.0, n) + 0.003 * hiss(n));
    assert!(share <= 0.05, "{share}");
}

#[test]
fn slow_pad_has_no_tempo() {
    let share = claimed(|n| chord(55.0, n) * (0.5 - 0.5 * (TAU * n as f32 / (8.0 * RATE as f32)).cos()));
    assert!(share <= 0.05, "{share}");
}

#[test]
fn chord_changes_have_no_tempo() {
    let share = claimed(|n| chord([55.0, 65.4, 49.0, 73.4][n / (6 * RATE as usize) % 4], n));
    assert!(share <= 0.05, "{share}");
}

#[test]
fn drum_over_a_chord_keeps_its_tempo() {
    let kick = metronome(100.0);
    let frames = run(60, 20.0, |n| 0.7 * kick(n) + 0.5 * chord(55.0, n) + 0.02 * hiss(n));
    let tempo = frames.last().unwrap().1.tempo;
    assert!((tempo - 100.0).abs() <= 3.0, "read as {tempo}");
}
