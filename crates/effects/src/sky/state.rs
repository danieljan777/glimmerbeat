//! What the sky does with the music. CPU only; drawing lives next door.

use glimmerbeat_analysis::AudioFeatures;
use std::f32::consts::TAU;

const DWELL: std::ops::Range<f32> = 30.0..60.0;
/// A change that is due waits this long for a beat.
const BEAT_WAIT: f32 = 5.0;
const SURGE_GAP: f32 = 15.0;
const FADE: f32 = 4.0;
/// Seconds for the motion phase to come round.
const LOOP: f32 = 120.0;
/// Radians per second the star field turns.
const TURN: f32 = 0.01;
const SHIFT_PER_BEAT: f32 = 0.08;
const METEOR_GAP: f32 = 2.0;
const METEOR_LIFE: f32 = 0.8;
const METEOR_BEAT: f32 = 0.7;
/// Waves kept at once: at the shortest gap between beats, about a second's worth,
/// which is what one needs to cross a wide window.
pub const WAVES: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Stars,
    MilkyWay,
    Aurora,
}

/// A shooting star, in window heights: `x` from the middle, `y` up from the bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meteor {
    pub from: [f32; 2],
    /// The whole way it travels.
    pub along: [f32; 2],
    pub age: f32,
}

pub struct SkyState {
    view: View,
    previous: View,
    fade: f32,
    /// Seconds of sound since the view changed.
    clock: f32,
    dwell: f32,
    hue: f32,
    shift: f32,
    shift_goal: f32,
    calm: f32,
    phase: f32,
    rotation: f32,
    /// Age and strength of the latest beats, newest first.
    waves: [(f32, f32); WAVES],
    meteor: Option<Meteor>,
    since_meteor: f32,
    rng: u64,
}

impl SkyState {
    pub fn new(seed: u64) -> Self {
        let mut state = Self {
            view: View::Stars,
            previous: View::Stars,
            fade: 1.0,
            clock: 0.0,
            dwell: DWELL.start,
            hue: 210.0,
            shift: 0.0,
            shift_goal: 0.0,
            calm: 0.0,
            phase: 0.0,
            rotation: 0.0,
            waves: [(10.0, 0.0); WAVES],
            meteor: None,
            since_meteor: METEOR_GAP,
            rng: seed,
        };
        state.dwell = state.between(DWELL.start, DWELL.end);
        state
    }

    pub fn update(&mut self, f: &AudioFeatures, dt: f32) {
        let dt = dt.clamp(0.0, 0.1);
        let ease = |tau: f32| 1.0 - (-dt / tau).exp();

        self.calm += (f32::from(f.silent) - self.calm) * ease(1.5);
        let motion = dt * (1.0 - 0.7 * self.calm);
        self.phase = (self.phase + motion * TAU / LOOP).rem_euclid(TAU);
        self.rotation = (self.rotation + motion * TURN).rem_euclid(TAU);
        if !f.silent {
            self.hue += (180.0 + 160.0 * f.tone - self.hue) * ease(4.0);
        }

        for wave in &mut self.waves {
            wave.0 = (wave.0 + dt).min(10.0);
        }
        if f.beat > 0.0 {
            self.waves.rotate_right(1);
            self.waves[0] = (0.0, f.beat);
            self.shift_goal += SHIFT_PER_BEAT;
        }
        self.shift += (self.shift_goal - self.shift) * ease(0.3);
        // Both wrap together, so the eased value never runs backwards.
        if self.shift >= 1.0 {
            self.shift -= 1.0;
            self.shift_goal -= 1.0;
        }

        self.fade = (self.fade + dt / FADE).min(1.0);
        if !f.silent {
            self.clock += dt;
            let due = self.clock >= self.dwell && (f.beat > 0.0 || self.clock >= self.dwell + BEAT_WAIT);
            if due || (f.surge > 0.0 && self.clock >= SURGE_GAP) {
                self.change();
            }
        }

        self.since_meteor += dt;
        if let Some(meteor) = &mut self.meteor {
            meteor.age += dt;
            if meteor.age >= METEOR_LIFE {
                self.meteor = None;
            }
        }
        if f.beat >= METEOR_BEAT && self.since_meteor >= METEOR_GAP && self.random() < 0.35 {
            self.shoot();
        }
    }

    fn change(&mut self) {
        self.previous = self.view;
        self.view = match self.view {
            View::Stars => View::MilkyWay,
            View::MilkyWay => View::Aurora,
            View::Aurora => View::Stars,
        };
        self.fade = 0.0;
        self.clock = 0.0;
        self.dwell = self.between(DWELL.start, DWELL.end);
    }

    fn shoot(&mut self) {
        let side = if self.random() < 0.5 { -1.0 } else { 1.0 };
        let from = [side * self.between(0.1, 0.7), self.between(0.65, 0.95)];
        let along = [-side * self.between(0.25, 0.55), -self.between(0.1, 0.3)];
        self.meteor = Some(Meteor { from, along, age: 0.0 });
        self.since_meteor = 0.0;
    }

    /// SplitMix64, mapped to 0..1.
    fn random(&mut self) -> f32 {
        self.rng = self.rng.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }

    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.random()
    }

    pub fn view(&self) -> View {
        self.view
    }

    /// How much of Stars, MilkyWay and Aurora to draw; they add up to one.
    pub fn weights(&self) -> [f32; 3] {
        let new = self.fade * self.fade * (3.0 - 2.0 * self.fade);
        let mut weights = [0.0; 3];
        weights[self.previous as usize] += 1.0 - new;
        weights[self.view as usize] += new;
        weights
    }

    pub fn hue(&self) -> f32 {
        self.hue
    }

    pub fn shift(&self) -> f32 {
        self.shift
    }

    pub fn calm(&self) -> f32 {
        self.calm
    }

    pub fn phase(&self) -> f32 {
        self.phase
    }

    pub fn rotation(&self) -> f32 {
        self.rotation
    }

    /// Seconds since the last beat and its strength.
    pub fn wave(&self) -> (f32, f32) {
        self.waves[0]
    }

    /// The same for the latest beats, newest first.
    pub fn waves(&self) -> [(f32, f32); WAVES] {
        self.waves
    }

    pub fn meteor(&self) -> Option<Meteor> {
        self.meteor
    }
}
