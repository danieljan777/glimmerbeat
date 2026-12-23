//! Which part of which clip is being danced, and how fast.

use super::Motion;
use super::body::Rng;
use glimmerbeat_analysis::AudioFeatures;

const SPEED: std::ops::RangeInclusive<f32> = 0.75..=1.35;
/// The most the speed changes in a second. Lower would look smoother but miss far more beats.
const SLEW: f32 = 1.5;
/// Smooths out a tempo reading that wobbles.
const TEMPO_TIME: f32 = 1.0;
const BLEND: f32 = 0.6;
/// How close to its end a clip waits for a beat to hand over.
const HAND_OVER: f32 = 1.2;

#[derive(Clone, Debug)]
pub struct Clip {
    pub duration: f32,
    /// Seconds at which a foot lands.
    pub steps: Vec<f32>,
}

impl Clip {
    pub fn of(motion: &Motion) -> Self {
        Self { duration: motion.duration(), steps: motion.steps.clone() }
    }
}

pub struct DanceState {
    clips: Vec<Clip>,
    rng: Rng,
    clip: usize,
    time: f32,
    speed: f32,
    /// The step being aimed for, and how many beats after the coming one it should land.
    target: Option<(f32, u8)>,
    phase: f32,
    /// Smoothed beats per minute, 0 while unknown.
    tempo: f32,
    /// The clip being left: which, where in it, and how much of it still shows.
    leaving: Option<(usize, f32, f32)>,
}

impl DanceState {
    /// `clips` must not be empty.
    pub fn new(clips: Vec<Clip>, seed: u64) -> Self {
        Self { clips, rng: Rng::new(seed), clip: 0, time: 0.0, speed: 1.0, target: None, phase: 0.0, tempo: 0.0, leaving: None }
    }

    pub fn clip(&self) -> usize {
        self.clip
    }

    pub fn time(&self) -> f32 {
        self.time
    }

    pub fn speed(&self) -> f32 {
        self.speed
    }

    /// (clip, time, weight) of the clip being faded out.
    pub fn blend(&self) -> Option<(usize, f32, f32)> {
        self.leaving
    }

    pub fn update(&mut self, features: &AudioFeatures, dt: f32) {
        let dt = dt.clamp(0.0, 0.1);
        let beat = features.tempo > 0.0 && features.beat_phase < self.phase - 0.5;
        self.phase = features.beat_phase;

        self.tempo = match features.tempo {
            t if t <= 0.0 => 0.0,
            t if self.tempo == 0.0 => t,
            t => self.tempo + (t - self.tempo) * (1.0 - (-dt / TEMPO_TIME).exp()),
        };
        // In silence the dancer comes to a stop.
        let wanted = if features.silent { 0.0 } else { self.wanted(features, beat) };
        self.speed += (wanted - self.speed).clamp(-SLEW * dt, SLEW * dt);
        self.time += dt * self.speed;
        if let Some((clip, time, weight)) = self.leaving {
            let weight = weight - dt / BLEND;
            self.leaving = (weight > 0.0).then_some((clip, time + dt * self.speed, weight));
        }

        let left = self.clips[self.clip].duration - self.time;
        // With music, wait for a beat; without one, or if none comes, go when the clip is nearly over.
        let due = if features.tempo > 0.0 { beat && left < HAND_OVER || left <= 0.0 } else { left < BLEND };
        if due {
            self.change();
        }
    }

    fn change(&mut self) {
        let others = self.clips.len() - 1;
        let next = if others == 0 {
            self.clip
        } else {
            (self.clip + 1 + (self.rng.next() * others as f32) as usize % others) % self.clips.len()
        };
        self.leaving = Some((self.clip, self.time, 1.0));
        (self.clip, self.time, self.target) = (next, 0.0, None);
    }

    /// The speed that brings a step to the coming beat.
    fn wanted(&mut self, features: &AudioFeatures, beat: bool) -> f32 {
        if self.tempo <= 0.0 {
            self.target = None;
            return 1.0;
        }
        let period = 60.0 / self.tempo;
        let until = (1.0 - features.beat_phase) * period;
        match self.target {
            // Aimed two beats ahead: the first of them has passed.
            Some((step, 1)) if beat && step > self.time => self.target = Some((step, 0)),
            Some((step, _)) if !beat && step > self.time => {}
            _ => self.target = self.choose(until, period),
        }
        match self.target {
            Some((step, ahead)) => {
                let away = until + f32::from(ahead) * period;
                ((step - self.time) / away.max(0.05)).clamp(*SPEED.start(), *SPEED.end())
            }
            None => 1.0,
        }
    }

    /// A step that can reach one of the next two beats at an allowed speed, as natural as possible.
    fn choose(&self, until: f32, period: f32) -> Option<(f32, u8)> {
        let steps = &self.clips[self.clip].steps;
        [(until, 0), (until + period, 1)].into_iter().find_map(|(away, ahead)| {
            let speed_for = |step: f32| (step - self.time) / away.max(0.05);
            (steps.iter().copied())
                .filter(|&step| SPEED.contains(&speed_for(step)))
                .min_by(|&a, &b| (speed_for(a) - self.speed).abs().total_cmp(&(speed_for(b) - self.speed).abs()))
                .map(|step| (step, ahead))
        })
    }
}
