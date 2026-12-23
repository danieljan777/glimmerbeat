//! Tunnel: rings of light flying towards you at the speed of the music.

use crate::Quality;
use crate::sprites::{Scene, Sprite, hsv};
use crate::stardust::Rng;
use glimmerbeat_analysis::AudioFeatures;
use std::f32::consts::TAU;

const RINGS: usize = 14;
/// Depth from one ring to the next.
const APART: f32 = 1.0;
/// The nearest a ring gets before it goes back to the far end.
const NEAR: f32 = 0.35;
const FAR: f32 = NEAR + RINGS as f32 * APART;
/// Radius in window heights at depth 1.
const RADIUS: f32 = 0.95;
/// Rings a second without a tempo and in silence.
const CRUISE: f32 = 0.6;
const DRIFT: f32 = 0.25;
/// How fast the beat's light fades, and the period of the wandering middle.
const FLASH: f32 = 0.25;
const WANDER: f32 = 40.0;
/// Loose squares flying past outside the rings, per point of a ring.
const DUST: usize = 5;

struct Ring {
    depth: f32,
    /// Fixed when the ring appears at the far end.
    hue: f32,
    twist: f32,
}

pub struct Tunnel {
    rings: Vec<Ring>,
    rng: Rng,
    points: usize,
    speed: f32,
    bass: f32,
    flash: f32,
    phase: f32,
    dust: Vec<Speck>,
}

struct Speck {
    depth: f32,
    angle: f32,
    /// How far out, in ring radii.
    out: f32,
}

fn dust(rng: &mut Rng, count: usize) -> Vec<Speck> {
    (0..count)
        .map(|_| Speck { depth: NEAR + rng.next() * (FAR - NEAR), angle: rng.next() * TAU, out: 1.1 + 1.6 * rng.next() })
        .collect()
}

fn points(quality: Quality) -> usize {
    match quality {
        Quality::Low => 96,
        Quality::Medium => 128,
        Quality::High => 192,
    }
}

impl Tunnel {
    pub fn new(seed: u64, quality: Quality) -> Self {
        let mut rng = Rng::new(seed);
        let rings = (0..RINGS)
            .map(|i| Ring {
                depth: NEAR + (i as f32 + 0.5) * APART,
                hue: 200.0 + 8.0 * i as f32,
                twist: rng.next() * TAU,
            })
            .collect();
        let dust = dust(&mut rng, DUST * points(quality));
        Self { rings, rng, points: points(quality), speed: DRIFT, bass: 0.0, flash: 0.0, phase: 0.0, dust }
    }

    /// Ring depths a second.
    pub fn speed(&self) -> f32 {
        self.speed
    }

    pub fn depths(&self) -> impl Iterator<Item = f32> + '_ {
        self.rings.iter().map(|r| r.depth)
    }
}

impl Scene for Tunnel {
    fn set_quality(&mut self, quality: Quality) {
        self.points = points(quality);
        self.dust = dust(&mut self.rng, DUST * self.points);
    }

    fn update(&mut self, f: &AudioFeatures, dt: f32) {
        let dt = dt.clamp(0.0, 0.1);
        let ease = |time: f32| 1.0 - (-dt / time).exp();
        let wanted = if f.silent {
            DRIFT
        } else if f.tempo > 0.0 {
            f.tempo / 60.0
        } else {
            CRUISE
        };
        self.speed += (wanted - self.speed) * ease(1.0);
        self.bass += (f.bass.clamp(0.0, 1.0) - self.bass) * ease(0.1);
        self.flash = (self.flash - dt / FLASH).max(0.0).max(f.beat.clamp(0.0, 1.0));
        self.phase = (self.phase + dt / WANDER).rem_euclid(1.0);
        let born = 200.0 + 140.0 * f.tone;
        for speck in &mut self.dust {
            speck.depth -= self.speed * dt;
            if speck.depth < NEAR {
                speck.depth += FAR - NEAR;
            }
        }
        for ring in &mut self.rings {
            ring.depth -= self.speed * dt;
            if ring.depth < NEAR {
                ring.depth += FAR - NEAR;
                ring.hue = born + 30.0 * self.rng.next() - 15.0;
                ring.twist = self.rng.next() * TAU;
            }
        }
    }

    fn draw(&self, _aspect: f32, out: &mut Vec<Sprite>) {
        let wide = 1.0 + 0.15 * self.bass;
        let thick = 1.0 + 1.5 * self.bass;
        let angle = self.phase * TAU;
        // The farther away, the more the tunnel has bent.
        let middle = |depth: f32| {
            let bend = (depth - NEAR) / FAR;
            [0.22 * bend * angle.sin(), 0.5 + 0.14 * bend * (angle * 2.0).cos()]
        };
        // Out of the dark at the far end, and gone before it fills the screen.
        let fade = |depth: f32| ((FAR - depth) / 3.0).clamp(0.0, 1.0) * ((depth - NEAR) / 0.4).clamp(0.0, 1.0);
        let light = 1.0 + 1.2 * self.flash;
        for speck in &self.dust {
            let near = 1.0 / speck.depth;
            let at = |depth: f32| {
                let [mx, my] = middle(depth);
                let r = RADIUS * wide * speck.out / depth;
                [mx + speck.angle.cos() * r, my + speck.angle.sin() * r]
            };
            let rgb = hsv(230.0 + 30.0 * speck.out, 0.5, 0.6 * fade(speck.depth) * light);
            // Stretched by the speed: the faster the flight, the longer the streak.
            let from = at((speck.depth + 0.12 * self.speed).min(FAR));
            let width = (0.003 * near).clamp(0.0012, 0.006) * thick;
            out.push(Sprite::line(from, at(speck.depth), width, [rgb[0], rgb[1], rgb[2], 0.0]));
        }
        for ring in &self.rings {
            let near = 1.0 / ring.depth;
            let [mx, my] = middle(ring.depth);
            let radius = RADIUS * wide * near;
            let glow = fade(ring.depth) * (0.3 + 1.2 * near.min(1.0)) * light;
            let width = (0.006 * near).clamp(0.0016, 0.012) * thick;
            // Three strands, the inner ones fainter, inside a soft halo.
            for (strand, (inside, bright)) in [(1.0, 1.0), (0.93, 0.65), (0.86, 0.3)].into_iter().enumerate() {
                let rgb = hsv(ring.hue + 14.0 * strand as f32, 0.8, glow * bright);
                let color = [rgb[0], rgb[1], rgb[2], 0.0];
                let halo = [rgb[0] * 0.06, rgb[1] * 0.06, rgb[2] * 0.06, 0.0];
                let at = |i: usize| {
                    let turn = ring.twist + i as f32 / self.points as f32 * TAU;
                    [mx + turn.cos() * radius * inside, my + turn.sin() * radius * inside]
                };
                for i in 0..self.points {
                    out.push(Sprite::line(at(i), at(i + 1), width, color));
                    if strand == 0 && i % 2 == 0 {
                        out.push(Sprite::dot(at(i), width * 8.0, 1.0, halo));
                    }
                }
            }
        }
    }
}
