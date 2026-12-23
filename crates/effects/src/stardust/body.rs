//! The dancer's pixels: where each one sits on the skeleton, in the skirt or in the hair.

use super::Motion;
use std::f32::consts::TAU;

/// How far skirt and hair may fall behind the body.
const MAX_DRAG: f32 = 0.06;
const SKIRT_SHARE: f32 = 0.16;
const HAIR_SHARE: f32 = 0.06;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Particle {
    /// Metres, floor at y = 0.
    pub position: [f32; 3],
    /// Brightness, also the phase of the twinkle.
    pub shade: f32,
}

/// Where the hips and head were a moment ago; skirt and hair follow these.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trail {
    pub hips: [f32; 3],
    pub head: [f32; 3],
}

enum Place {
    /// Around the bone from `from` to `to`.
    Bone { from: usize, to: usize, along: f32, turn: f32, out: f32, radius: f32 },
    /// `down` 0 at the waist, 1 at the hem.
    Skirt { turn: f32, down: f32 },
    /// `along` 0 at the head, 1 at the tip of the ponytail.
    Hair { along: f32, offset: [f32; 3] },
}

pub struct Body {
    places: Vec<(Place, f32)>,
    hips: usize,
    head: usize,
    left_leg: usize,
    right_leg: usize,
}

pub(crate) struct Rng(u64);

impl Rng {
    pub(crate) fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// 0..1, splitmix64.
    pub(crate) fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut x = self.0;
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((x ^ (x >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// Thickness of the body part that ends at this joint.
fn radius(joint: &str) -> f32 {
    let part = joint.trim_start_matches("Left").trim_start_matches("Right");
    match part {
        "LowerBack" | "Spine" => 0.095,
        "Spine1" | "Neck" => 0.115,
        "Head_end" => 0.095,
        "Neck1" | "Head" => 0.045,
        "UpLeg" => 0.08,
        "Leg" => 0.07,
        "Foot" => 0.05,
        "ToeBase" | "ToeBase_end" => 0.033,
        "Shoulder" => 0.06,
        "Arm" => 0.055,
        "ForeArm" => 0.042,
        "Hand" => 0.03,
        _ => 0.016,
    }
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn length(a: [f32; 3]) -> f32 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

fn unit(a: [f32; 3]) -> [f32; 3] {
    scale(a, 1.0 / length(a).max(1e-6))
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// The offset of a trailing point, never longer than `MAX_DRAG`.
fn drag(behind: [f32; 3], now: [f32; 3]) -> [f32; 3] {
    let d = sub(behind, now);
    scale(d, (MAX_DRAG / length(d).max(1e-6)).min(1.0))
}

impl Body {
    pub fn new(motion: &Motion, count: usize, seed: u64) -> Self {
        let find = |name: &str| motion.names.iter().position(|n| n == name).unwrap_or(0);
        let first = &motion.frames[0];
        // Bones share the pixels by their surface.
        let bones: Vec<(usize, usize, f32, f32)> = motion
            .parents
            .iter()
            .enumerate()
            .filter_map(|(to, &from)| {
                let from = from?;
                let r = radius(&motion.names[to]);
                let surface = length(sub(first[to], first[from])) * r;
                Some((from, to, r, surface))
            })
            .collect();
        let total: f32 = bones.iter().map(|b| b.3).sum();
        let mut rng = Rng::new(seed);
        let skirt = (count as f32 * SKIRT_SHARE) as usize;
        let hair = (count as f32 * HAIR_SHARE) as usize;
        let places = (0..count)
            .map(|i| {
                let place = if i < skirt {
                    Place::Skirt { turn: rng.next() * TAU, down: rng.next().sqrt() }
                } else if i < skirt + hair {
                    let along = rng.next();
                    let spread = 0.015 + 0.03 * (along * 3.0).min(1.0) * (1.0 - along * 0.6);
                    let offset = std::array::from_fn(|_| (rng.next() - 0.5) * 2.0 * spread);
                    Place::Hair { along, offset }
                } else {
                    let mut at = rng.next() * total;
                    let &(from, to, radius, _) = bones
                        .iter()
                        .find(|b| {
                            at -= b.3;
                            at < 0.0
                        })
                        .unwrap_or(bones.last().unwrap_or(&(0, 0, 0.02, 0.0)));
                    // Mostly near the surface, so the shape keeps a clear edge.
                    let out = 0.6 + 0.4 * rng.next().sqrt();
                    Place::Bone { from, to, along: rng.next(), turn: rng.next() * TAU, out, radius }
                };
                (place, 0.35 + 0.65 * rng.next())
            })
            .collect();
        Self {
            places,
            hips: find("Hips"),
            head: find("Head"),
            left_leg: find("LeftUpLeg"),
            right_leg: find("RightUpLeg"),
        }
    }

    /// The trail of a body that has been standing still.
    pub fn rest(&self, joints: &[[f32; 3]]) -> Trail {
        Trail { hips: joints[self.hips], head: joints[self.head] }
    }

    pub fn place(&self, joints: &[[f32; 3]], trail: &Trail, out: &mut Vec<Particle>) {
        let hips = joints[self.hips];
        let head = joints[self.head];
        let across = sub(joints[self.left_leg], joints[self.right_leg]);
        // Flat on the floor plane, so the ponytail hangs behind whichever way the dancer faces.
        let back = scale(unit(cross(across, [0.0, 1.0, 0.0])), -1.0);
        let (hip_drag, head_drag) = (drag(trail.hips, hips), drag(trail.head, head));
        out.clear();
        out.extend(self.places.iter().map(|(place, shade)| {
            let position = match *place {
                Place::Bone { from, to, along, turn, out, radius } => {
                    let (a, b) = (joints[from], joints[to]);
                    let way = unit(sub(b, a));
                    let other = if way[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
                    let u = unit(cross(way, other));
                    let v = cross(way, u);
                    let (sin, cos) = turn.sin_cos();
                    let around = add(scale(u, cos), scale(v, sin));
                    add(add(a, scale(sub(b, a), along)), scale(around, radius * out))
                }
                Place::Skirt { turn, down } => {
                    let wide = 0.12 + 0.24 * down;
                    let folds = 1.0 + 0.12 * (turn * 9.0).sin() * down;
                    let (sin, cos) = turn.sin_cos();
                    let flat = [cos * wide * folds, 0.06 - 0.42 * down, sin * wide * folds];
                    add(add(hips, flat), scale(hip_drag, down))
                }
                Place::Hair { along, offset } => {
                    let fall = [0.0, 0.1 - 0.4 * along * along, 0.0];
                    let tail = add(add(head, fall), scale(back, 0.08 + 0.14 * along));
                    add(add(tail, offset), scale(head_drag, along))
                }
            };
            Particle { position, shade: *shade }
        }));
    }
}
