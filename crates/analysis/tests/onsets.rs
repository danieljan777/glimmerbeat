use glimmerbeat_analysis::{Analyzer, AudioFeatures, FeatureDelay};
use std::f32::consts::TAU;

const RATE: u32 = 48_000;

/// Returns (time, features) for every 1/60 s frame.
fn frames(signal: impl Fn(f32) -> f32, seconds: f32) -> Vec<(f32, AudioFeatures)> {
    let mut a = Analyzer::new(RATE);
    let chunk = RATE as usize / 60;
    (0..(seconds * 60.0) as usize)
        .map(|frame| {
            let buf: Vec<f32> =
                (0..chunk).map(|i| signal((frame * chunk + i) as f32 / RATE as f32)).collect();
            a.push(&buf);
            ((frame + 1) as f32 / 60.0, a.update(1.0 / 60.0))
        })
        .collect()
}

/// 60 Hz thumps repeating every `period` seconds.
fn taps(period: f32) -> impl Fn(f32) -> f32 {
    move |t| {
        let since = t % period;
        0.8 * (-since * 30.0).exp() * (TAU * 60.0 * since).sin()
    }
}

fn beat_times(f: &[(f32, AudioFeatures)]) -> Vec<f32> {
    f.iter().filter(|(_, x)| x.beat > 0.0).map(|(t, _)| *t).collect()
}

#[test]
fn metronome_120_bpm() {
    let found: Vec<f32> = beat_times(&frames(taps(0.5), 10.0)).into_iter().filter(|t| *t > 1.9).collect();
    assert_eq!(found.len(), 16, "{found:?}");
    for (i, t) in found.iter().enumerate() {
        let expected = 2.0 + 0.5 * i as f32;
        assert!((t - expected).abs() <= 0.05, "beat {i} at {t}, expected {expected}");
    }
}

#[test]
fn steady_tone_has_no_beats() {
    let f = frames(|t| 0.5 * (TAU * 60.0 * t).sin(), 6.0);
    let late: Vec<f32> = beat_times(&f).into_iter().filter(|t| *t > 1.0).collect();
    assert!(late.is_empty(), "{late:?}");
}

#[test]
fn silence_has_no_beats() {
    assert!(beat_times(&frames(|_| 0.0, 5.0)).is_empty());
}

#[test]
fn beats_respect_min_gap() {
    let found = beat_times(&frames(taps(0.06), 6.0));
    for pair in found.windows(2) {
        assert!(pair[1] - pair[0] >= 0.12 - 1e-3, "{found:?}");
    }
}

#[test]
fn chorus_triggers_one_surge() {
    let noise = |t: f32| {
        let amp = if t < 6.0 { 0.1 } else { 0.6 };
        amp * ((t * RATE as f32 * 12.9898).sin() * 43_758.547).fract()
    };
    let surges: Vec<f32> =
        frames(noise, 12.0).into_iter().filter(|(_, x)| x.surge > 0.0).map(|(t, _)| t).collect();
    assert_eq!(surges.len(), 1, "{surges:?}");
    assert!(surges[0] > 6.0 && surges[0] <= 7.0, "{surges:?}");
}

fn loud(x: f32) -> AudioFeatures {
    AudioFeatures { loudness: x, ..Default::default() }
}

fn beat(x: f32) -> AudioFeatures {
    AudioFeatures { beat: x, ..Default::default() }
}

#[test]
fn delay_zero_returns_latest() {
    let mut d = FeatureDelay::new();
    d.push(1.0, loud(0.2));
    d.push(1.1, loud(0.7));
    assert_eq!(d.sample(1.1, 0.0), loud(0.7));
}

#[test]
fn delay_shifts_in_time() {
    let mut d = FeatureDelay::new();
    let mut seen = Vec::new();
    for i in 0..20 {
        let now = 0.5 + 0.1 * i as f64;
        d.push(now, beat(if i == 5 { 1.0 } else { 0.0 }));
        if d.sample(now, 0.2).beat > 0.0 {
            seen.push(i);
        }
    }
    assert_eq!(seen, [7]);
}

#[test]
fn delay_keeps_skipped_beats() {
    let mut d = FeatureDelay::new();
    d.push(1.0, beat(0.0));
    d.push(1.1, beat(0.9));
    d.push(1.2, beat(0.0));
    assert_eq!(d.sample(1.3, 0.0).beat, 0.9);
    assert_eq!(d.sample(1.4, 0.0).beat, 0.0);
}

/// Beat strengths of the same thumps at a given number of updates a second.
fn strengths(rate: usize) -> Vec<f32> {
    let mut a = Analyzer::new(RATE);
    let signal = taps(0.5);
    let (mut sent, mut found) = (0, Vec::new());
    for frame in 1..=rate * 10 {
        let until = frame * RATE as usize / rate;
        let buf: Vec<f32> = (sent..until).map(|i| signal(i as f32 / RATE as f32)).collect();
        sent = until;
        a.push(&buf);
        let f = a.update(1.0 / rate as f32);
        if f.beat > 0.0 && frame > rate * 2 {
            found.push(f.beat);
        }
    }
    found
}

#[test]
fn beats_do_not_depend_on_the_screen_refresh_rate() {
    let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
    let at_60 = strengths(60);
    for rate in [75, 120, 144, 165] {
        let other = strengths(rate);
        assert_eq!(other.len(), at_60.len(), "{rate}");
        assert!(mean(&other) > 0.75 * mean(&at_60), "{rate}: {} {}", mean(&other), mean(&at_60));
    }
}
