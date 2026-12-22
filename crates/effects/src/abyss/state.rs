//! How the Abyss spiral moves. CPU only; drawing lives next door.

use glimmerbeat_analysis::AudioFeatures;
use std::f32::consts::TAU;

const SPAWN_EVERY: f32 = 0.11;
const LIFETIME: f32 = 9.0;
const SPIN: f32 = 0.22;
const REVERSAL_COOLDOWN: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    pub age: f32,
    pub bass: f32,
    pub mid: f32,
    pub high: f32,
    /// Colour in degrees.
    pub hue: f32,
    pub quiet: bool,
    pub phase: f32,
    pub seed: f32,
}

pub struct AbyssState {
    rings: Vec<Ring>,
    rotation: f32,
    direction: f32,
    target_direction: f32,
    since_reversal: f32,
    pinch: f32,
    hue: f32,
    spawn_clock: f32,
    time: f32,
    rng: u64,
}

impl AbyssState {
    pub fn new(seed: u64) -> Self {
        Self {
            rings: Vec::new(),
            rotation: 0.0,
            direction: 1.0,
            target_direction: 1.0,
            since_reversal: REVERSAL_COOLDOWN,
            pinch: 0.0,
            hue: 210.0,
            spawn_clock: 0.0,
            time: 0.0,
            rng: seed,
        }
    }

    pub fn update(&mut self, f: &AudioFeatures, dt: f32) {
        // A long stall (sleep, hidden window) must not spawn a burst of rings.
        let dt = dt.clamp(0.0, 0.1);
        self.time += dt;
        self.since_reversal += dt;
        self.pinch *= (-3.0 * dt).exp();
        if f.beat > 0.0 {
            self.pinch = self.pinch.max(0.35);
        }
        if f.surge > 0.0 {
            self.pinch = 1.0;
            if self.since_reversal >= REVERSAL_COOLDOWN {
                self.target_direction = -self.target_direction;
                self.since_reversal = 0.0;
            }
        }
        let step = 2.0 * dt;
        self.direction += (self.target_direction - self.direction).clamp(-step, step);
        self.rotation = (self.rotation + SPIN * self.direction * dt).rem_euclid(TAU);
        if !f.silent {
            // Dark sounds are blue, bright ones run through magenta to orange.
            let goal = 190.0 + 210.0 * f.tone;
            self.hue += (goal - self.hue) * (1.0 - (-dt / 4.0).exp());
        }

        for ring in &mut self.rings {
            ring.age += dt;
        }
        self.rings.retain(|r| r.age < LIFETIME);

        self.spawn_clock += dt;
        while self.spawn_clock >= SPAWN_EVERY {
            self.spawn_clock -= SPAWN_EVERY;
            let seed = self.random() * TAU;
            self.rings.push(Ring {
                age: self.spawn_clock,
                bass: f.bass,
                mid: f.mid,
                high: f.high,
                hue: self.hue.rem_euclid(360.0),
                quiet: f.silent,
                phase: (self.time * 4.0) % TAU,
                seed,
            });
        }
    }

    /// SplitMix64, mapped to 0..1.
    fn random(&mut self) -> f32 {
        self.rng = self.rng.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn rings(&self) -> &[Ring] {
        &self.rings
    }

    pub fn rotation(&self) -> f32 {
        self.rotation
    }

    pub fn direction(&self) -> f32 {
        self.direction
    }

    pub fn pinch(&self) -> f32 {
        self.pinch
    }
}
