//! Fireflies: warm points drifting in the dark, pushed out by the bass.

use crate::Quality;
use crate::sprites::{Scene, Sprite, hsv, treble};
use crate::stardust::Rng;
use glimmerbeat_analysis::AudioFeatures;
use std::f32::consts::TAU;

pub fn count(quality: Quality) -> usize {
    match quality {
        Quality::Low => 150,
        Quality::Medium => 300,
        Quality::High => 600,
    }
}

/// Far, middle, near: size of the body, brightness, speed in window heights a second.
const DEPTHS: [(f32, f32, f32); 3] = [(0.004, 0.45, 0.012), (0.007, 0.8, 0.022), (0.012, 1.3, 0.035)];
/// How fast a blink fades.
const BLINK: f32 = 0.4;
/// The field is a little bigger than the window, so nothing pops at the edge.
const MARGIN: f32 = 0.04;

struct Fly {
    /// Home place in 0..1 of the field, both ways.
    at: [f32; 2],
    depth: usize,
    heading: f32,
    turn: f32,
    hue: f32,
    blink: f32,
}

pub struct Fireflies {
    flies: Vec<Fly>,
    rng: Rng,
    /// Speed and brightness: 1 with sound, 0.3 in silence.
    wake: f32,
    push: f32,
    /// 1 with sound, sinking to 0 as the swarm draws together.
    spread: f32,
    tone: f32,
    due: f32,
}

impl Fireflies {
    pub fn new(seed: u64, quality: Quality) -> Self {
        let mut scene =
            Self { flies: Vec::new(), rng: Rng::new(seed), wake: 0.3, push: 0.0, spread: 1.0, tone: 0.0, due: 0.0 };
        scene.set_quality(quality);
        scene
    }
}

impl Scene for Fireflies {
    fn set_quality(&mut self, quality: Quality) {
        let wanted = count(quality);
        self.flies.truncate(wanted);
        while self.flies.len() < wanted {
            let i = self.flies.len();
            let rng = &mut self.rng;
            self.flies.push(Fly {
                at: [rng.next(), rng.next()],
                depth: i % 3,
                heading: rng.next() * TAU,
                turn: rng.next() * 2.0 - 1.0,
                hue: rng.next() * 40.0 - 20.0,
                blink: 0.0,
            });
        }
    }

    fn update(&mut self, f: &AudioFeatures, dt: f32) {
        let dt = dt.clamp(0.0, 0.1);
        let ease = |time: f32| 1.0 - (-dt / time).exp();
        let wake = if f.silent { 0.3 } else { 1.0 };
        self.wake += (wake - self.wake) * ease(0.5);
        self.push += (f.bass.clamp(0.0, 1.0) - self.push) * ease(0.15);
        self.spread += (if f.silent { 0.0 } else { 1.0 } - self.spread) * ease(1.0);
        self.tone += (f.tone - self.tone) * ease(2.0);
        for fly in &mut self.flies {
            fly.blink = (fly.blink - dt / BLINK).max(0.0);
            // A slow weave: the heading keeps turning, and the turning changes.
            fly.heading = (fly.heading + fly.turn * dt).rem_euclid(TAU);
            fly.turn = (fly.turn + (self.rng.next() - 0.5) * 4.0 * dt).clamp(-1.0, 1.0);
            let step = DEPTHS[fly.depth].2 * self.wake * dt;
            fly.at[0] = (fly.at[0] + fly.heading.cos() * step).rem_euclid(1.0);
            fly.at[1] = (fly.at[1] + fly.heading.sin() * step).rem_euclid(1.0);
        }
        let treble = treble(f.high);
        if treble > 0.1 && !f.silent {
            self.due += treble * self.flies.len() as f32 / 3.0 * dt;
        }
        while self.due >= 1.0 {
            self.due -= 1.0;
            let i = (self.rng.next() * self.flies.len() as f32) as usize % self.flies.len();
            self.flies[i].blink = 1.0;
        }
    }

    fn draw(&self, aspect: f32, out: &mut Vec<Sprite>) {
        let swell = (1.0 + 0.35 * self.push) * (0.65 + 0.35 * self.spread);
        for fly in &self.flies {
            let (size, light, _) = DEPTHS[fly.depth];
            let x = (fly.at[0] - 0.5) * (aspect + 2.0 * MARGIN);
            let y = (fly.at[1] - 0.5) * (1.0 + 2.0 * MARGIN);
            // Pushed out from the middle; past the edge it stays at the edge.
            let pos = [
                (x * swell).clamp(-aspect / 2.0 - MARGIN, aspect / 2.0 + MARGIN),
                0.5 + (y * swell).clamp(-0.5 - MARGIN, 0.5 + MARGIN),
            ];
            let glow = light * (0.3 + 0.7 * self.wake) * (1.0 + 2.0 * fly.blink);
            let rgb = hsv(35.0 + 40.0 * self.tone + fly.hue, 0.75, glow);
            let lit = |k: f32| [rgb[0] * k, rgb[1] * k, rgb[2] * k, 0.0];
            // A wide faint halo, a warm glow and a bright core.
            out.push(Sprite::dot(pos, size * 9.0, 1.0, lit(0.04)));
            out.push(Sprite::dot(pos, size * 3.2, 1.0, lit(0.3)));
            out.push(Sprite::dot(pos, size * 0.8, 0.35, lit(1.3)));
        }
    }
}
