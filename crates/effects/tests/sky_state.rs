use glimmerbeat_analysis::AudioFeatures;
use glimmerbeat_effects::sky::{SkyState, View};
use std::f32::consts::TAU;

const DT: f32 = 1.0 / 60.0;

fn music() -> AudioFeatures {
    AudioFeatures { bass: 0.5, mid: 0.5, high: 0.5, loudness: 0.5, tone: 0.5, ..Default::default() }
}

fn quiet() -> AudioFeatures {
    AudioFeatures { silent: true, ..Default::default() }
}

/// Runs for `seconds` and returns (time, view) of every change; `input` gets the step number.
fn changes(state: &mut SkyState, seconds: f32, input: impl Fn(u32) -> AudioFeatures) -> Vec<(f32, View, AudioFeatures)> {
    let mut seen = state.view();
    let mut out = Vec::new();
    for step in 0..(seconds / DT) as u32 {
        let features = input(step);
        state.update(&features, DT);
        if state.view() != seen {
            seen = state.view();
            out.push(((step + 1) as f32 * DT, seen, features));
        }
    }
    out
}

fn gaps(changes: &[(f32, View, AudioFeatures)]) -> Vec<f32> {
    let times: Vec<f32> = std::iter::once(0.0).chain(changes.iter().map(|c| c.0)).collect();
    times.windows(2).map(|w| w[1] - w[0]).collect()
}

#[test]
fn starts_with_stars() {
    let state = SkyState::new(1);
    assert_eq!(state.view(), View::Stars);
    assert_eq!(state.weights(), [1.0, 0.0, 0.0]);
}

#[test]
fn changes_on_a_beat() {
    let mut state = SkyState::new(1);
    let seen = changes(&mut state, 200.0, |i| AudioFeatures { beat: if i % 30 == 29 { 0.5 } else { 0.0 }, ..music() });
    assert!(seen.len() >= 3);
    assert!(seen.iter().all(|c| c.2.beat > 0.0));
    assert!(gaps(&seen).iter().all(|g| (29.9..=60.6).contains(g)), "{:?}", gaps(&seen));
}

#[test]
fn changes_without_beats() {
    let seen = changes(&mut SkyState::new(1), 200.0, |_| music());
    assert!(seen.len() >= 3);
    assert!(gaps(&seen).iter().all(|g| (34.9..=65.1).contains(g)), "{:?}", gaps(&seen));
}

#[test]
fn surges_change_at_most_every_fifteen_seconds() {
    let seen = changes(&mut SkyState::new(1), 100.0, |_| AudioFeatures { surge: 1.0, ..music() });
    let views: Vec<View> = seen.iter().map(|c| c.1).collect();
    assert_eq!(views[..3], [View::MilkyWay, View::Aurora, View::Stars]);
    assert!(gaps(&seen).iter().all(|g| (14.95..=15.1).contains(g)), "{:?}", gaps(&seen));
}

#[test]
fn fade_takes_four_seconds() {
    let mut state = SkyState::new(1);
    let mut since = None;
    for step in 0..3600 {
        state.update(&AudioFeatures { surge: if step == 1000 { 1.0 } else { 0.0 }, ..music() }, DT);
        let w = state.weights();
        assert!((w.iter().sum::<f32>() - 1.0).abs() < 1e-5);
        if state.view() == View::MilkyWay {
            let t = *since.get_or_insert(step);
            let seconds = (step - t) as f32 * DT;
            if (seconds - 2.0).abs() < DT / 2.0 {
                assert!(w[0] > 0.3 && w[1] > 0.3, "{w:?}");
            }
            if (seconds - 4.1).abs() < DT / 2.0 {
                assert_eq!(w, [0.0, 1.0, 0.0]);
            }
        }
    }
    assert!(since.is_some());
}

#[test]
fn silence_calms_and_freezes() {
    let turned = |a: f32, b: f32| (b - a).rem_euclid(TAU);
    let mut state = SkyState::new(1);
    let loud = AudioFeatures { tone: 0.9, ..music() };
    changes(&mut state, 19.0, |_| loud);
    let before = state.phase();
    changes(&mut state, 1.0, |_| loud);
    let playing = turned(before, state.phase());
    state.update(&quiet(), DT);
    let hue = state.hue();
    assert!(changes(&mut state, 600.0, |_| quiet()).is_empty());
    assert_eq!(state.hue(), hue);
    assert!(state.calm() > 0.99);
    let before = state.phase();
    changes(&mut state, 1.0, |_| quiet());
    let ratio = turned(before, state.phase()) / playing;
    assert!((ratio - 0.3).abs() < 0.02, "{ratio}");
}

#[test]
fn beat_moves_colours() {
    let mut state = SkyState::new(1);
    state.update(&AudioFeatures { beat: 0.5, ..music() }, DT);
    changes(&mut state, 2.0, |_| music());
    assert!((state.shift() - 0.08).abs() < 0.002, "{}", state.shift());
}

#[test]
fn shooting_stars_are_rare() {
    let starts = |beat: f32| {
        let mut state = SkyState::new(1);
        let mut starts = Vec::new();
        let mut age = f32::INFINITY;
        for step in 0..120 * 60 {
            state.update(&AudioFeatures { beat, ..music() }, DT);
            if let Some(meteor) = state.meteor() {
                if meteor.age < age {
                    starts.push(step as f32 * DT);
                }
                age = meteor.age;
            } else {
                age = f32::INFINITY;
            }
        }
        starts
    };
    let strong = starts(1.0);
    assert!(strong.len() >= 10, "{}", strong.len());
    assert!(strong.windows(2).all(|w| w[1] - w[0] >= 1.99), "{strong:?}");
    assert!(starts(0.5).is_empty());
}

#[test]
fn hours_stay_in_range() {
    let mut state = SkyState::new(1);
    for step in 0..3 * 36_000 {
        state.update(&AudioFeatures { beat: if step % 5 == 0 { 0.8 } else { 0.0 }, ..music() }, 0.1);
        assert!((0.0..TAU).contains(&state.phase()) && (0.0..TAU).contains(&state.rotation()));
        assert!((0.0..1.0).contains(&state.shift()), "{}", state.shift());
        assert!(state.wave().0 <= 10.0);
    }
}

#[test]
fn same_seed_same_sky() {
    let story = |seed| {
        let mut state = SkyState::new(seed);
        let mut meteors = Vec::new();
        let mut views = Vec::new();
        for step in 0..200 * 60 {
            state.update(&AudioFeatures { beat: if step % 30 == 29 { 1.0 } else { 0.0 }, ..music() }, DT);
            views.push(state.view());
            meteors.extend(state.meteor().map(|m| (m.from, m.along)));
        }
        (views, meteors)
    };
    assert_eq!(story(7), story(7));
    assert!(story(7).0 != story(8).0);
}

#[test]
fn a_new_beat_keeps_the_older_waves() {
    let mut state = SkyState::new(1);
    state.update(&AudioFeatures { beat: 0.6, ..music() }, DT);
    changes(&mut state, 0.5, |_| music());
    state.update(&AudioFeatures { beat: 0.4, ..music() }, DT);
    let waves = state.waves();
    assert_eq!(waves[0], (0.0, 0.4));
    assert!((waves[1].0 - 0.5).abs() < 0.03 && waves[1].1 == 0.6, "{waves:?}");
}
