//! Kaleidoscope: a few wandering points, turned and mirrored into a pattern.

use crate::Quality;
use crate::sprites::{Scene, Sprite, hsv, treble};
use crate::stardust::Rng;
use glimmerbeat_analysis::AudioFeatures;
use std::f32::consts::TAU;

/// Seconds for one full round of the pattern at rest. Every point moves in
/// whole multiples of it, so the round closes without a jump.
const ROUND: f32 = 90.0;
/// Each point drags a short thread: copies of where it was.
const THREAD: usize = 4;
const THREAD_STEP: f32 = 0.004;
const SECTORS: [u32; 4] = [6, 8, 10, 12];
const KEEP: f32 = 20.0;
const FADE: f32 = 1.0;

fn count(quality: Quality) -> usize {
    match quality {
        Quality::Low => 200,
        Quality::Medium => 350,
        Quality::High => 500,
    }
}

struct Point {
    /// Rounds per round, and starting places, for the two waves of the radius
    /// and the one of the angle.
    turns: [f32; 3],
    start: [f32; 3],
    /// Where its swing is centred, 0 the middle and 1 the corner.
    reach: f32,
    tint: f32,
    size: f32,
}

pub struct Kaleidoscope {
    points: Vec<Point>,
    rng: Rng,
    phase: f32,
    bass: f32,
    high: f32,
    tone: f32,
    wake: f32,
    sectors: u32,
    previous: u32,
    since_change: f32,
}

impl Kaleidoscope {
    pub fn new(seed: u64, quality: Quality) -> Self {
        let mut scene = Self {
            points: Vec::new(),
            rng: Rng::new(seed),
            phase: 0.0,
            bass: 0.0,
            high: 0.0,
            tone: 0.0,
            wake: 0.0,
            sectors: 8,
            previous: 8,
            since_change: 0.0,
        };
        scene.set_quality(quality);
        scene
    }

    pub fn sectors(&self) -> u32 {
        self.sectors
    }

    /// Radius (0..1) and angle (0..1 of half a sector) of a point.
    fn place(point: &Point, phase: f32) -> (f32, f32) {
        let wave = |i: usize| (TAU * (point.turns[i] * phase + point.start[i])).sin();
        let r = point.reach + 0.14 * wave(0) + 0.08 * wave(1);
        (r.clamp(0.02, 1.0), 0.5 + 0.5 * wave(2))
    }
}

impl Scene for Kaleidoscope {
    fn set_quality(&mut self, quality: Quality) {
        let wanted = count(quality);
        self.points.truncate(wanted);
        while self.points.len() < wanted {
            let rng = &mut self.rng;
            let mut whole = |most: f32| (rng.next() * most).floor() + 1.0;
            let turns = [whole(6.0), whole(11.0), whole(4.0)];
            self.points.push(Point {
                turns,
                start: [rng.next(), rng.next(), rng.next()],
                reach: 0.05 + 0.75 * rng.next(),
                tint: rng.next(),
                size: 0.0035 + 0.006 * rng.next() * rng.next(),
            });
        }
    }

    fn update(&mut self, f: &AudioFeatures, dt: f32) {
        let dt = dt.clamp(0.0, 0.1);
        let ease = |time: f32| 1.0 - (-dt / time).exp();
        let rate = if f.silent { 0.15 } else { 1.0 + 2.0 * f.mid.clamp(0.0, 1.0) };
        self.phase = (self.phase + rate * dt / ROUND).rem_euclid(1.0);
        self.bass += (f.bass.clamp(0.0, 1.0) - self.bass) * ease(0.15);
        self.high += (treble(f.high) - self.high) * ease(0.3);
        self.tone += (f.tone - self.tone) * ease(2.0);
        self.wake += (if f.silent { 0.0 } else { 1.0 } - self.wake) * ease(0.7);
        self.since_change = (self.since_change + dt).min(2.0 * KEEP);
        if f.beat >= 0.3 && self.since_change >= KEEP && !f.silent {
            self.previous = self.sectors;
            let others: Vec<u32> = SECTORS.into_iter().filter(|&s| s != self.sectors).collect();
            self.sectors = others[(self.rng.next() * others.len() as f32) as usize % others.len()];
            self.since_change = 0.0;
        }
    }

    fn draw(&self, aspect: f32, out: &mut Vec<Sprite>) {
        let mix = if self.previous == self.sectors { 1.0 } else { (self.since_change / FADE).min(1.0) };
        // Out to the corners of the window when the bass opens it.
        let corner = aspect.hypot(1.0) / 2.0 * (1.05 + 0.25 * self.bass);
        for (sectors, weight) in [(self.sectors, mix), (self.previous, 1.0 - mix)] {
            if weight <= 0.0 {
                continue;
            }
            let wedge = TAU / sectors as f32;
            for point in &self.points {
                let hue = 300.0 * self.tone + 130.0 * point.tint + 120.0 * self.high;
                let rgb = hsv(hue, 0.8, 1.0);
                // The thread: where the point is, then where it was.
                let mut thread = [(0.0, 0.0); THREAD];
                for (tail, place) in thread.iter_mut().enumerate() {
                    let (r, a) = Self::place(point, self.phase - tail as f32 * THREAD_STEP);
                    *place = (r * corner, a * wedge / 2.0);
                }
                let glow = (0.5 + 0.5 * self.wake) * weight;
                let lit = |k: f32| [rgb[0] * glow * k, rgb[1] * glow * k, rgb[2] * glow * k, 0.0];
                for k in 0..sectors {
                    for side in [1.0, -1.0] {
                        let at = |(r, angle): (f32, f32)| {
                            let turn = k as f32 * wedge + side * angle;
                            [r * turn.cos(), 0.5 + r * turn.sin()]
                        };
                        out.push(Sprite::dot(at(thread[0]), point.size * 1.2, 0.4, lit(0.9)));
                        for tail in 1..THREAD {
                            let fade = 1.0 - tail as f32 / THREAD as f32;
                            let width = point.size * 0.55 * fade + 0.0008;
                            out.push(Sprite::line(at(thread[tail]), at(thread[tail - 1]), width, lit(0.7 * fade)));
                        }
                    }
                }
            }
        }
    }
}
