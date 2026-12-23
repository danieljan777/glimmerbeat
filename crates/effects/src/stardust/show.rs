//! What the music does to the pixels: scatter, dust, swell and sparks.

use super::body::{Particle, Rng};
use glimmerbeat_analysis::AudioFeatures;
use std::f32::consts::TAU;

const BURST: f32 = 0.35;
const GATHERED: f32 = 2.2;
const COOLDOWN: f32 = 15.0;
/// Seconds to fall to dust, and to rise again.
const FALL: f32 = 2.0;
const RISE: f32 = 1.2;
const SPARK_LIFE: f32 = 0.9;
/// Sparks start above this much treble.
const SPARK_AT: f32 = 0.6;
const SPARKS_PER_SECOND: f32 = 240.0;

struct Spark {
    position: [f32; 3],
    velocity: [f32; 3],
    age: f32,
}

pub struct Show {
    rng: Rng,
    since_burst: f32,
    /// False until the first surge.
    burst: bool,
    dust: f32,
    swell: f32,
    sparks: Vec<Spark>,
    owed: f32,
}

/// 0..1 numbers that stay with a pixel from frame to frame.
fn hash(index: usize, salt: u32) -> f32 {
    let x = (index as u32 ^ salt.wrapping_mul(0x9E37_79B9)).wrapping_mul(0x2C1B_3C6D);
    let x = (x ^ (x >> 15)).wrapping_mul(0x297A_2D39);
    (x >> 8) as f32 / (1u32 << 24) as f32
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Show {
    pub const MAX_SPARKS: usize = 600;

    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed ^ 0x5A0C),
            since_burst: COOLDOWN,
            burst: false,
            dust: 0.0,
            swell: 1.0,
            sparks: Vec::new(),
            owed: 0.0,
        }
    }

    /// How far apart the dancer has flown, 0..1.
    pub fn scatter(&self) -> f32 {
        if !self.burst || self.since_burst >= GATHERED {
            0.0
        } else if self.since_burst < BURST {
            (self.since_burst / BURST * TAU / 4.0).sin()
        } else {
            smooth((GATHERED - self.since_burst) / (GATHERED - BURST))
        }
    }

    /// Size of a pixel relative to its size in quiet.
    pub fn swell(&self) -> f32 {
        self.swell
    }

    pub fn sparks(&self) -> usize {
        self.sparks.len()
    }

    /// `sources` are the places sparks fly from.
    pub fn update(&mut self, features: &AudioFeatures, dt: f32, sources: &[[f32; 3]]) {
        let dt = dt.clamp(0.0, 0.1);
        self.since_burst = (self.since_burst + dt).min(COOLDOWN);
        if features.surge > 0.0 && self.since_burst >= COOLDOWN {
            (self.since_burst, self.burst) = (0.0, true);
        }
        let step = if features.silent { dt / FALL } else { -dt / RISE };
        self.dust = (self.dust + step).clamp(0.0, 1.0);
        self.swell += (1.0 + 0.35 * features.bass - self.swell) * (1.0 - (-dt / 0.05).exp());

        self.sparks.retain_mut(|s| {
            s.age += dt;
            s.velocity[1] -= 1.2 * dt;
            for (p, v) in s.position.iter_mut().zip(s.velocity) {
                *p += v * dt;
            }
            s.position[1] = s.position[1].max(0.0);
            s.age < SPARK_LIFE
        });
        let strength = ((features.high - SPARK_AT) / (1.0 - SPARK_AT)).clamp(0.0, 1.0);
        self.owed = if strength > 0.0 { self.owed + SPARKS_PER_SECOND * strength * dt } else { 0.0 };
        while self.owed >= 1.0 && !sources.is_empty() {
            self.owed -= 1.0;
            if self.sparks.len() < Self::MAX_SPARKS {
                let from = sources[(self.rng.next() * sources.len() as f32) as usize % sources.len()];
                let (sin, cos) = (self.rng.next() * TAU).sin_cos();
                let out = 0.2 + 0.5 * self.rng.next();
                let velocity = [cos * out, 0.2 + 0.7 * self.rng.next(), sin * out];
                self.sparks.push(Spark { position: from, velocity, age: 0.0 });
            }
        }
    }

    /// Moves the dancer's pixels and adds the sparks.
    pub fn apply(&self, particles: &mut Vec<Particle>) {
        let scatter = self.scatter();
        if scatter > 0.0 || self.dust > 0.0 {
            for (i, p) in particles.iter_mut().enumerate() {
                let [x, y, z] = &mut p.position;
                if scatter > 0.0 {
                    let (sin, cos) = (hash(i, 1) * TAU).sin_cos();
                    let far = scatter * (0.2 + 1.2 * hash(i, 2));
                    *x += cos * far;
                    *z += sin * far;
                    *y = (*y + far * (hash(i, 3) - 0.35)).max(0.0);
                }
                // Each pixel lets go a little later than the last, so it pours rather than drops.
                let fallen = smooth(self.dust * 1.6 - 0.6 * hash(i, 4));
                *x += (*x * 0.4 + (hash(i, 5) - 0.5) * 0.3) * fallen;
                *z += (*z * 0.4 + (hash(i, 6) - 0.5) * 0.3) * fallen;
                *y += (0.03 * hash(i, 7) - *y) * fallen;
                p.shade *= 1.0 - 0.75 * fallen;
            }
        }
        particles.extend(self.sparks.iter().map(|s| Particle {
            position: s.position,
            // Brighter than any pixel of the body, fading with age.
            shade: 2.0 * (1.0 - s.age / SPARK_LIFE),
        }));
    }
}
