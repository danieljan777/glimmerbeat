//! Ripples: rings spreading on dark water, seen at a slant.

use crate::Quality;
use crate::sprites::{Scene, Sprite, hsv, treble};
use crate::stardust::Rng;
use glimmerbeat_analysis::AudioFeatures;
use std::f32::consts::TAU;

/// Where the water ends, in window heights.
pub const HORIZON: f32 = 0.7;
/// The farthest water is this many times farther than the nearest.
const FAR: f32 = 4.0;
/// The weakest beat that makes a big ring.
const BEAT: f32 = 0.3;
/// Seconds a big ring and a drop's ring last, and how long a drop falls first.
const BIG: f32 = 3.5;
const SMALL: f32 = 1.2;
const FALL: f32 = 0.15;

pub fn max_rings(quality: Quality) -> usize {
    match quality {
        Quality::Low => 40,
        Quality::Medium => 70,
        Quality::High => 110,
    }
}

struct Ring {
    /// Place across the window (-0.5..0.5) and depth (1 near, `FAR` far).
    across: f32,
    depth: f32,
    age: f32,
    /// Radius it grows to, in window heights at depth 1.
    reach: f32,
    light: f32,
    big: bool,
}

impl Ring {
    fn life(&self) -> f32 {
        if self.big { BIG } else { FALL + SMALL }
    }
}

pub struct Ripples {
    rings: Vec<Ring>,
    rng: Rng,
    most: usize,
    due: f32,
    tone: f32,
}

impl Ripples {
    pub fn new(seed: u64, quality: Quality) -> Self {
        // The first drop of a silent start comes almost at once.
        Self { rings: Vec::new(), rng: Rng::new(seed), most: max_rings(quality), due: 0.9, tone: 0.0 }
    }

    pub fn rings(&self) -> usize {
        self.rings.len()
    }

    fn add(&mut self, reach: f32, light: f32, big: bool) {
        while self.rings.len() >= self.most {
            self.rings.remove(0);
        }
        let across = self.rng.next() - 0.5;
        // Even over the picture, not over the distance.
        let depth = 1.0 / (1.0 - self.rng.next() * (1.0 - 1.0 / FAR));
        self.rings.push(Ring { across, depth, age: 0.0, reach, light, big });
    }
}

impl Scene for Ripples {
    fn set_quality(&mut self, quality: Quality) {
        self.most = max_rings(quality);
        let extra = self.rings.len().saturating_sub(self.most);
        self.rings.drain(..extra);
    }

    fn update(&mut self, f: &AudioFeatures, dt: f32) {
        let dt = dt.clamp(0.0, 0.1);
        self.tone += (f.tone - self.tone) * (1.0 - (-dt / 2.0).exp());
        for ring in &mut self.rings {
            ring.age += dt;
        }
        self.rings.retain(|r| r.age < r.life());
        if f.beat >= BEAT {
            let bass = f.bass.clamp(0.0, 1.0);
            self.add(0.3 + 0.45 * bass, 0.9 + 0.8 * bass, true);
        }
        // Drops a second: a slow one in silence, many with the treble.
        let rate = if f.silent { 1.0 / 3.0 } else { 4.0 + 21.0 * treble(f.high) };
        self.due += rate * dt;
        while self.due >= 1.0 {
            self.due -= 1.0;
            let reach = 0.06 + 0.06 * self.rng.next();
            self.add(reach, 0.8, false);
        }
    }

    fn draw(&self, aspect: f32, out: &mut Vec<Sprite>) {
        let hue = 190.0 + 140.0 * self.tone;
        sheen(aspect, hue, out);
        for ring in &self.rings {
            let near = 1.0 / ring.depth;
            // Screen height of the ring's middle: nearest at the bottom.
            let y = HORIZON - (HORIZON - 0.02) * near;
            let x = ring.across * aspect;
            let tint = hsv(hue + 40.0 * (ring.across + near), 0.55, 1.0);
            let lit = |k: f32| [tint[0] * k, tint[1] * k, tint[2] * k, 0.0];
            let age = if ring.big { ring.age } else { ring.age - FALL };
            if age < 0.0 {
                let height = 0.12 * near * (1.0 - ring.age / FALL);
                let foot = [x, (y + height).min(HORIZON)];
                let top = [x, (y + height + 0.035 * near + 0.01).min(HORIZON)];
                out.push(Sprite::line(foot, top, 0.0022 * (0.4 + near), lit(0.7)));
                continue;
            }
            let t = age / (ring.life() - if ring.big { 0.0 } else { FALL });
            let fade = (1.0 - t).max(0.0) * ring.light * 2.0 * (0.45 + 0.55 * near);
            let echoes: &[f32] = if ring.big { &[1.0, 0.72, 0.45] } else { &[1.0] };
            for (e, echo) in echoes.iter().enumerate() {
                let radius = ring.reach * near * (1.0 - (1.0 - t) * (1.0 - t)) * echo;
                // Set by the size it will reach, so no point shifts as it grows.
                let points = ((ring.reach * near * echo * 300.0) as usize).clamp(24, 160);
                // The water is seen at a slant: a circle shows as a flat ellipse.
                let at = |i: usize| {
                    let angle = i as f32 / points as f32 * TAU;
                    let pos = [x + angle.cos() * radius, (y + angle.sin() * radius * 0.32).min(HORIZON)];
                    (pos, 0.75 - 0.25 * angle.sin())
                };
                let width = 0.0032 * (0.45 + near);
                let dim = fade / (1.0 + e as f32);
                for i in 0..points {
                    let (from, facing) = at(i);
                    let (to, _) = at(i + 1);
                    out.push(Sprite::line(from, to, width, lit(dim * facing)));
                    if i % 4 == 0 {
                        out.push(Sprite::dot(from, width * 7.0, 1.0, lit(dim * facing * 0.07)));
                    }
                }
            }
        }
    }
}

/// The light along the horizon and its broken reflection.
fn sheen(aspect: f32, hue: f32, out: &mut Vec<Sprite>) {
    let tint = hsv(hue, 0.6, 1.0);
    let lit = |k: f32| [tint[0] * k, tint[1] * k, tint[2] * k, 0.0];
    let steps = (aspect / 0.18).ceil() as i32 + 1;
    for i in 0..=steps {
        let x = -aspect / 2.0 + aspect * i as f32 / steps as f32;
        out.push(Sprite::dot([x, HORIZON + 0.01], 0.36, 1.0, lit(0.012)));
    }
    // Broken into short strokes by the water, fainter as it comes near.
    for i in 0..16 {
        let down = i as f32 / 16.0;
        let y = HORIZON - 0.015 - 0.5 * down * (0.4 + 0.6 * down);
        let middle = (i as f32 * 2.3).sin() * (0.01 + 0.05 * down);
        let half = 2 + (i * 5 % 4);
        for j in -half..=half {
            let pos = [middle + j as f32 * 0.007, y];
            out.push(Sprite::dot(pos, 0.014, 1.0, lit(0.05 * (1.0 - down))));
        }
    }
}
