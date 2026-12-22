use glimmerbeat_analysis::{Analyzer, AudioFeatures};
use std::f32::consts::TAU;

fn sine(hz: f32, amp: f32) -> impl Fn(f32) -> f32 {
    move |t| amp * (TAU * hz * t).sin()
}

/// Feeds `signal` in 1/60 s chunks and returns the last features.
fn run_at(a: &mut Analyzer, signal: impl Fn(f32) -> f32, rate: u32, seconds: f32, fps: f32) -> AudioFeatures {
    let dt = 1.0 / fps;
    let chunk = (rate as f32 * dt) as usize;
    let mut n = 0usize;
    let mut last = AudioFeatures::default();
    for _ in 0..(seconds * fps).round() as usize {
        let buf: Vec<f32> = (0..chunk).map(|i| signal((n + i) as f32 / rate as f32)).collect();
        n += chunk;
        a.push(&buf);
        last = a.update(dt);
    }
    last
}

fn run(signal: impl Fn(f32) -> f32, rate: u32, seconds: f32) -> AudioFeatures {
    run_at(&mut Analyzer::new(rate), signal, rate, seconds, 60.0)
}

fn check_three_tones(rate: u32) {
    let b = run(sine(60.0, 0.5), rate, 2.0);
    assert!(b.bass > 0.5 && b.mid < 0.1 && b.high < 0.1, "60 Hz: {b:?}");
    let m = run(sine(1000.0, 0.5), rate, 2.0);
    assert!(m.mid > 0.5 && m.bass < 0.1 && m.high < 0.1, "1 kHz: {m:?}");
    let h = run(sine(8000.0, 0.5), rate, 2.0);
    assert!(h.high > 0.5 && h.bass < 0.1 && h.mid < 0.1, "8 kHz: {h:?}");
}

#[test]
fn tone_60hz_is_bass() {
    let f = run(sine(60.0, 0.5), 48_000, 2.0);
    assert!(f.bass > 0.5 && f.mid < 0.1 && f.high < 0.1, "{f:?}");
}

#[test]
fn tone_1khz_is_mid() {
    let f = run(sine(1000.0, 0.5), 48_000, 2.0);
    assert!(f.mid > 0.5 && f.bass < 0.1 && f.high < 0.1, "{f:?}");
}

#[test]
fn tone_8khz_is_high() {
    let f = run(sine(8000.0, 0.5), 48_000, 2.0);
    assert!(f.high > 0.5 && f.bass < 0.1 && f.mid < 0.1, "{f:?}");
}

#[test]
fn bands_hold_at_44100() {
    check_three_tones(44_100);
}

#[test]
fn rate_16000_does_not_panic() {
    let f = run(sine(60.0, 0.5), 16_000, 2.0);
    assert!(f.bass > 0.5, "{f:?}");
}

#[test]
fn quiet_and_loud_match() {
    let q = run(sine(60.0, 0.05), 48_000, 10.0);
    let l = run(sine(60.0, 0.8), 48_000, 10.0);
    assert!((q.bass - l.bass).abs() < 0.1, "{q:?} {l:?}");
}

#[test]
fn silence_is_silent() {
    let f = run(|_| 0.0, 48_000, 1.0);
    assert!(f.silent, "{f:?}");
    assert_eq!([f.bass, f.mid, f.high, f.loudness, f.tone, f.beat, f.surge], [0.0; 7]);
}

#[test]
fn noise_floor_not_amplified() {
    let noise = |t: f32| 0.0003 * ((t * 48_000.0 * 12.9898).sin() * 43_758.547).fract();
    let f = run(noise, 48_000, 15.0);
    assert!(f.silent && f.loudness < 0.05, "{f:?}");
}

#[test]
fn tone_rises_with_pitch() {
    let lo = run(sine(200.0, 0.5), 48_000, 2.0);
    let hi = run(sine(5000.0, 0.5), 48_000, 2.0);
    assert!(lo.tone < hi.tone, "{lo:?} {hi:?}");
}

#[test]
fn bad_samples_stay_finite() {
    let f = run(
        |t| match (t * 48_000.0) as usize % 3 {
            0 => f32::NAN,
            1 => f32::INFINITY,
            _ => 0.5,
        },
        48_000,
        1.0,
    );
    for v in [f.bass, f.mid, f.high, f.loudness, f.tone, f.beat, f.surge] {
        assert!(v.is_finite() && (0.0..=1.0).contains(&v), "{f:?}");
    }
}

#[test]
fn decay_is_time_based() {
    let after = |fps: f32| {
        let mut a = Analyzer::new(48_000);
        run_at(&mut a, sine(60.0, 0.5), 48_000, 2.0, fps);
        run_at(&mut a, |_| 0.0, 48_000, 0.5, fps).bass
    };
    let (slow, fast) = (after(30.0), after(120.0));
    assert!((slow - fast).abs() < 0.05, "{slow} {fast}");
}
