use glimmerbeat_analysis::AudioFeatures;
use glimmerbeat_effects::maze::{GRID, MazeState};

const DT: f32 = 1.0 / 60.0;

/// Music with a steady beat; `frame` counts from the start.
fn beat_at(frame: u32, bpm: f32) -> AudioFeatures {
    let beats = frame as f64 * f64::from(bpm) / 3600.0;
    AudioFeatures {
        tempo: bpm,
        beat_phase: beats.fract() as f32,
        loudness: 0.6,
        bass: 0.5,
        ..Default::default()
    }
}

fn silence() -> AudioFeatures {
    AudioFeatures { silent: true, ..Default::default() }
}

/// Ten seconds each of different music, silence and surges.
fn wild(frame: u32) -> AudioFeatures {
    let mut f = match (frame / 600) % 5 {
        0 => beat_at(frame, 120.0),
        1 => beat_at(frame, 180.0),
        2 => AudioFeatures { loudness: 0.5, ..Default::default() },
        3 => silence(),
        _ => beat_at(frame, 70.0),
    };
    if frame.is_multiple_of(211) {
        f.surge = 1.0;
    }
    f
}

fn under(state: &MazeState) -> (i32, i32) {
    let [x, y] = state.position();
    (x.floor() as i32, y.floor() as i32)
}

fn turn_between(a: f32, b: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    ((b - a + PI).rem_euclid(TAU) - PI).abs()
}

#[test]
fn never_inside_a_wall() {
    let mut state = MazeState::new(1);
    for frame in 0..36_000 {
        state.update(&wild(frame), DT);
        let (x, y) = under(&state);
        assert!(state.open(x, y), "frame {frame} at {:?}", state.position());
    }
}

#[test]
fn route_never_ends() {
    let mut state = MazeState::new(2);
    for frame in 0..36_000 {
        state.update(&wild(frame), DT);
        let (x, y) = under(&state);
        let ways = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().filter(|(dx, dy)| state.open(x + dx, y + dy)).count();
        assert!(ways >= 1, "frame {frame}");
    }
}

/// Times of turn starts after ten seconds, as distances from the nearest beat.
fn turns_off_beat(surge_at: Option<u32>) -> Vec<f32> {
    let mut state = MazeState::new(3);
    let (mut was, mut off) = (false, Vec::new());
    for frame in 0..7200 {
        let mut f = beat_at(frame, 120.0);
        if Some(frame) == surge_at {
            f.surge = 1.0;
        }
        state.update(&f, DT);
        let near_change = surge_at.is_some_and(|s| [s, s + 180].iter().any(|&c| (c..c + 120).contains(&frame)));
        if state.turning() && !was && frame > 600 && !near_change {
            // Seconds from the beat; beats are half a second apart.
            let phase = f.beat_phase;
            off.push(phase.min(1.0 - phase) * 0.5);
        }
        was = state.turning();
    }
    off
}

#[test]
fn turns_begin_on_the_beat() {
    for surge_at in [None, Some(1234)] {
        let off = turns_off_beat(surge_at);
        assert!(off.len() > 20, "{}", off.len());
        let worst = off.iter().copied().fold(0.0, f32::max);
        assert!(worst <= 0.1, "{worst} s off, surge {surge_at:?}");
    }
}

#[test]
fn tempo_sets_the_pace() {
    for (f, expected) in [(None, 2.0), (Some(AudioFeatures::default()), 1.2), (Some(silence()), 0.5)] {
        let mut state = MazeState::new(4);
        let mut start = 0.0;
        for frame in 0..1200 {
            if frame == 600 {
                start = state.distance();
            }
            state.update(&f.unwrap_or_else(|| beat_at(frame, 120.0)), DT);
        }
        let pace = (state.distance() - start) / 10.0;
        assert!((pace - expected).abs() <= 0.1, "{pace} instead of {expected}");
    }
}

#[test]
fn no_jerks_when_tempo_jumps() {
    let mut state = MazeState::new(5);
    let (mut distance, mut heading) = (state.distance(), state.heading());
    for frame in 0..3600 {
        let bpm = if (frame / 180) % 2 == 0 { 70.0 } else { 180.0 };
        state.update(&beat_at(frame, bpm), DT);
        let moved = state.distance() - distance;
        assert!((0.0..=0.2).contains(&moved), "{moved} in frame {frame}");
        assert!(turn_between(heading, state.heading()) <= 0.3, "frame {frame}");
        (distance, heading) = (state.distance(), state.heading());
    }
}

#[test]
fn surge_at_most_every_eight_seconds() {
    let mut state = MazeState::new(6);
    let mut fast = 0;
    for frame in 0..1800 {
        let mut f = beat_at(frame, 120.0);
        f.surge = 1.0;
        state.update(&f, DT);
        fast += usize::from(state.speed() > 3.0);
    }
    // Four surges of three seconds at most in thirty.
    assert!(fast > 300 && fast <= 4 * 200, "{fast}");
}

#[test]
fn hours_stay_exact() {
    let mut state = MazeState::new(7);
    for frame in 0..3 * 3600 * 60 {
        state.update(&beat_at(frame, 150.0), DT);
    }
    let [x, y] = state.position();
    let size = GRID as f32;
    assert!((0.0..size).contains(&x) && (0.0..size).contains(&y));
    let open = (0..GRID as i32).flat_map(|y| (0..GRID as i32).map(move |x| (x, y))).filter(|&(x, y)| state.open(x, y)).count();
    assert!(open <= 200, "{open}");
    assert!(state.heading().is_finite());
}

#[test]
fn same_seed_same_route() {
    let walk = |seed| {
        let mut state = MazeState::new(seed);
        (0..3600)
            .map(|frame| {
                state.update(&beat_at(frame, 120.0), DT);
                state.position()
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(walk(8), walk(8));
    assert!(walk(8) != walk(9));
}

#[test]
fn side_passages_keep_coming() {
    let mut state = MazeState::new(10);
    let mut most = 0;
    for frame in 0..18_000 {
        state.update(&beat_at(frame, 120.0), DT);
        // After the first minute nothing laid at the start is left.
        if frame > 3600 && frame % 120 == 0 {
            let open = (0..GRID as i32).flat_map(|y| (0..GRID as i32).map(move |x| (x, y))).filter(|&(x, y)| state.open(x, y)).count();
            most = most.max(open);
        }
    }
    // The route alone is at most 33 cells.
    assert!(most > 36, "{most}");
}
