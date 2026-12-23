//! Fireworks: every strong beat bursts into sparks above a dark horizon.

use crate::Quality;
use crate::sprites::{Scene, Sprite, hsv};
use crate::stardust::Rng;
use glimmerbeat_analysis::AudioFeatures;
use std::f32::consts::TAU;

pub const MAX_BURSTS: usize = 8;
/// The weakest beat that bursts, and the shortest gap between such bursts.
const STRONG: f32 = 0.35;
const GAP: f32 = 0.25;
/// With sound and no strong beat for this long, a small burst comes anyway.
const PATIENCE: f32 = 2.5;
const SALVO: usize = 5;
const SALVO_GAP: f32 = 2.0;
/// Seconds a burst lasts, the last part of them twinkling, and the rocket's trail.
const LIFE: f32 = 1.8;
const TWINKLE: f32 = 0.6;
const TRAIL: f32 = 0.15;

struct Burst {
    /// `x` as -0.4..0.4 of the room left beside the burst, `y` in window heights.
    at: [f32; 2],
    age: f32,
    power: f32,
    hue: f32,
    seed: u64,
}

pub struct Fireworks {
    bursts: Vec<Burst>,
    rng: Rng,
    sparks: usize,
    /// Seconds since the last burst and since the last salvo.
    since: f32,
    since_salvo: f32,
}

fn sparks(quality: Quality) -> usize {
    match quality {
        Quality::Low => 150,
        Quality::Medium => 250,
        Quality::High => 400,
    }
}

impl Fireworks {
    pub fn new(seed: u64, quality: Quality) -> Self {
        Self {
            bursts: Vec::with_capacity(MAX_BURSTS),
            rng: Rng::new(seed),
            sparks: sparks(quality),
            since: PATIENCE - 1.0,
            since_salvo: SALVO_GAP,
        }
    }

    /// Bursts still burning.
    pub fn bursts(&self) -> usize {
        self.bursts.len()
    }

    fn launch(&mut self, power: f32, tone: f32) {
        if self.bursts.len() == MAX_BURSTS {
            self.bursts.remove(0);
        }
        let rng = &mut self.rng;
        let at = [rng.next() * 0.8 - 0.4, 0.5 + 0.35 * rng.next()];
        let hue = 180.0 + 160.0 * tone + rng.next() * 80.0 - 40.0;
        let seed = (rng.next() * 16_000_000.0) as u64;
        self.bursts.push(Burst { at, age: 0.0, power, hue, seed });
        self.since = 0.0;
    }
}

impl Scene for Fireworks {
    fn set_quality(&mut self, quality: Quality) {
        self.sparks = sparks(quality);
    }

    fn update(&mut self, f: &AudioFeatures, dt: f32) {
        let dt = dt.clamp(0.0, 0.1);
        for burst in &mut self.bursts {
            burst.age += dt;
        }
        self.bursts.retain(|b| b.age < LIFE);
        self.since = (self.since + dt).min(60.0);
        self.since_salvo = (self.since_salvo + dt).min(60.0);
        if f.silent {
            return;
        }
        if f.surge > 0.0 && self.since_salvo >= SALVO_GAP {
            self.since_salvo = 0.0;
            for _ in 0..SALVO {
                self.launch(f.beat.max(0.6), f.tone);
            }
        } else if f.beat >= STRONG && self.since >= GAP {
            self.launch(f.beat.min(1.0), f.tone);
        } else if self.since >= PATIENCE {
            self.launch(0.3, f.tone);
        }
    }

    fn draw(&self, aspect: f32, out: &mut Vec<Sprite>) {
        horizon_glow(aspect, out);
        let narrow = aspect.min(1.0);
        for burst in &self.bursts {
            let t = burst.age;
            let fade = (1.0 - t / LIFE).max(0.0).powf(1.5);
            let lit = |k: f32| {
                let rgb = hsv(burst.hue, 0.8, k);
                [rgb[0], rgb[1], rgb[2], 0.0]
            };
            // Fast at first, slowed by the air, then sinking.
            let radius = (0.1 + 0.25 * burst.power) * narrow;
            // Far enough from the sides for the whole burst to show.
            let x = burst.at[0] * 2.0 * (aspect / 2.0 - radius).max(0.0);
            let y = burst.at[1].min(0.98 - radius);
            if t < TRAIL {
                for i in 0..12 {
                    let down = i as f32 / 12.0;
                    let pos = [x, y - 0.03 - 0.22 * down];
                    let color = lit((1.0 - down) * (1.0 - t / TRAIL));
                    let below = [x, pos[1] - 0.22 / 12.0];
                    out.push(Sprite::line(below, pos, 0.004 * (1.0 - down) + 0.001, color));
                }
                let color = lit(0.5 * (1.0 - t / TRAIL));
                out.push(Sprite::dot([x, y], 0.12, 1.0, color));
            }
            let flown = radius * (1.0 - (-3.0 * t).exp());
            let drop = 0.05 * t * t;
            let mut rng = Rng::new(burst.seed);
            let n = (self.sparks as f32 * (0.5 + burst.power)) as usize;
            for _ in 0..n {
                let angle = rng.next() * TAU;
                let speed = 0.12 + 0.88 * rng.next().sqrt();
                let phase = rng.next();
                let mut glow = 1.6 * fade;
                if t > LIFE - TWINKLE && (phase + t * 9.0).fract() < 0.5 {
                    glow *= 0.15;
                }
                let [dx, dy] = [angle.cos() * speed, angle.sin() * speed];
                let head = [x + dx * flown, y + dy * flown - drop];
                // A streak back to where it was a moment ago, thinning as it dies.
                let past = (t - 0.11).max(0.0);
                let before = radius * (1.0 - (-3.0 * past).exp());
                let tail = [x + dx * before, y + dy * before - 0.05 * past * past];
                let width = 0.0028 * (0.4 + 0.6 * fade);
                out.push(Sprite::line(tail, head, width, lit(glow * 0.55)));
                out.push(Sprite::dot(head, width * 1.7, 0.3, lit(glow)));
            }
        }
        hills(aspect, out);
    }
}

/// A faint light along the horizon.
fn horizon_glow(aspect: f32, out: &mut Vec<Sprite>) {
    let steps = (aspect / 0.2).ceil() as i32 + 1;
    for i in 0..=steps {
        let x = -aspect / 2.0 + aspect * i as f32 / steps as f32;
        out.push(Sprite::dot([x, 0.08], 0.45, 1.0, [0.004, 0.003, 0.010, 0.0]));
    }
}

/// Black hills that hide whatever falls behind them.
fn hills(aspect: f32, out: &mut Vec<Sprite>) {
    const STEP: f32 = 0.004;
    let columns = (aspect / STEP).ceil() as i32 + 1;
    for i in 0..=columns {
        let x = -aspect / 2.0 + i as f32 * STEP;
        let top = 0.075 + 0.028 * (x * 3.1).sin() + 0.015 * (x * 8.3 + 1.0).sin();
        // Columns overlap, so no light shows between them.
        out.push(Sprite::line([x, -0.01], [x, top], STEP * 1.8, [0.0008, 0.0006, 0.0016, 1.0]));
    }
}
