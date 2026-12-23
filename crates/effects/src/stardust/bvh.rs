//! Reads BVH motion capture into joint positions.

use super::motion::{MAX_FRAMES, MAX_JOINTS, Motion, MotionError};

type Matrix = [[f32; 3]; 3];
const IDENTITY: Matrix = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

#[derive(Clone, Copy)]
enum Channel {
    Move(usize),
    Turn(usize),
}

struct Joint {
    parent: Option<usize>,
    offset: [f32; 3],
    channels: Vec<Channel>,
}

fn mul(a: &Matrix, b: &Matrix) -> Matrix {
    std::array::from_fn(|r| std::array::from_fn(|c| (0..3).map(|k| a[r][k] * b[k][c]).sum()))
}

fn apply(m: &Matrix, v: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|r| (0..3).map(|k| m[r][k] * v[k]).sum())
}

fn turn(axis: usize, degrees: f32) -> Matrix {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
    let mut m = IDENTITY;
    (m[a][a], m[a][b], m[b][a], m[b][b]) = (cos, -sin, sin, cos);
    m
}

struct Words<'a>(std::str::SplitWhitespace<'a>);

impl<'a> Words<'a> {
    fn next(&mut self) -> Result<&'a str, MotionError> {
        self.0.next().ok_or(MotionError("cut short"))
    }

    fn expect(&mut self, word: &str) -> Result<(), MotionError> {
        if self.next()? == word { Ok(()) } else { Err(MotionError("unexpected word")) }
    }

    fn number(&mut self) -> Result<f32, MotionError> {
        let v: f32 = self.next()?.parse().map_err(|_| MotionError("not a number"))?;
        if v.is_finite() { Ok(v) } else { Err(MotionError("not a finite number")) }
    }
}

pub fn parse(text: &str) -> Result<Motion, MotionError> {
    let mut words = Words(text.split_whitespace());
    let (joints, names) = skeleton(&mut words)?;

    words.expect("Frames:")?;
    let count = words.number()? as usize;
    words.expect("Frame")?;
    words.expect("Time:")?;
    let frame_time = words.number()?;
    if count > MAX_FRAMES {
        return Err(MotionError("too many frames"));
    }

    let mut frames = Vec::new();
    let mut turns: Vec<Matrix> = Vec::new();
    for _ in 0..count {
        let mut positions: Vec<[f32; 3]> = Vec::with_capacity(joints.len());
        turns.clear();
        for joint in &joints {
            let mut offset = joint.offset;
            let mut local = IDENTITY;
            for &channel in &joint.channels {
                let value = words.number()?;
                match channel {
                    Channel::Move(axis) => offset[axis] += value,
                    Channel::Turn(axis) => local = mul(&local, &turn(axis, value)),
                }
            }
            let (position, around) = match joint.parent {
                Some(p) => {
                    let moved = apply(&turns[p], offset);
                    (std::array::from_fn(|i| positions[p][i] + moved[i]), mul(&turns[p], &local))
                }
                None => (offset, local),
            };
            positions.push(position);
            turns.push(around);
        }
        frames.push(positions);
    }

    let parents = joints.iter().map(|j| j.parent).collect();
    Motion { frame_time, parents, names, frames, steps: Vec::new() }.checked()
}

/// Reads up to and including `MOTION`, with an explicit stack instead of recursion.
fn skeleton(words: &mut Words) -> Result<(Vec<Joint>, Vec<String>), MotionError> {
    words.expect("HIERARCHY")?;
    let mut joints: Vec<Joint> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    loop {
        match words.next()? {
            kind @ ("ROOT" | "JOINT" | "End") => {
                let parent = open.last().copied();
                let name = words.next()?;
                let name = match (kind, parent) {
                    ("End", Some(p)) => format!("{}_end", names[p]),
                    ("ROOT", None) | ("JOINT", Some(_)) => name.to_owned(),
                    _ => return Err(MotionError("joint in the wrong place")),
                };
                if joints.len() == MAX_JOINTS || name.len() > 64 {
                    return Err(MotionError("skeleton too large"));
                }
                words.expect("{")?;
                words.expect("OFFSET")?;
                let offset = [words.number()?, words.number()?, words.number()?];
                open.push(joints.len());
                joints.push(Joint { parent, offset, channels: Vec::new() });
                names.push(name);
            }
            "CHANNELS" => {
                let joint = *open.last().ok_or(MotionError("channels outside a joint"))?;
                for _ in 0..words.number()?.min(6.0) as usize {
                    let name = words.next()?;
                    let axis = match name.chars().next() {
                        Some('X') => 0,
                        Some('Y') => 1,
                        Some('Z') => 2,
                        _ => return Err(MotionError("unknown channel")),
                    };
                    joints[joint].channels.push(match &name[1..] {
                        "position" => Channel::Move(axis),
                        "rotation" => Channel::Turn(axis),
                        _ => return Err(MotionError("unknown channel")),
                    });
                }
            }
            "}" => {
                open.pop().ok_or(MotionError("unbalanced braces"))?;
            }
            "MOTION" if open.is_empty() && !joints.is_empty() => return Ok((joints, names)),
            _ => return Err(MotionError("unexpected word")),
        }
    }
}
