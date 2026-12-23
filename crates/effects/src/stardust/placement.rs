//! Where on the floor a clip is danced and which way it faces.

use super::Motion;

/// A turn about the vertical axis, then a move across the floor.
#[derive(Clone, Copy, Debug, Default)]
pub struct Placement {
    yaw: f32,
    shift: [f32; 2],
}

/// The direction from the right side of the body to the left, seen from above.
fn across(motion: &Motion, pose: &[[f32; 3]]) -> [f32; 2] {
    let find = |name: &str| pose[motion.names.iter().position(|n| n == name).unwrap_or(0)];
    let mut sum = [0.0, 0.0];
    for (left, right) in [("LeftUpLeg", "RightUpLeg"), ("LeftArm", "RightArm")] {
        let (l, r) = (find(left), find(right));
        sum = [sum[0] + l[0] - r[0], sum[1] + l[2] - r[2]];
    }
    sum
}

fn hips(motion: &Motion, pose: &[[f32; 3]]) -> [f32; 2] {
    let p = pose[motion.names.iter().position(|n| n == "Hips").unwrap_or(0)];
    [p[0], p[2]]
}

fn turn(yaw: f32, [x, z]: [f32; 2]) -> [f32; 2] {
    let (sin, cos) = yaw.sin_cos();
    [cos * x - sin * z, sin * x + cos * z]
}

impl Placement {
    /// The placement that makes `new` stand where `old` stands, facing the same way.
    pub fn matching(motion: &Motion, old: &[[f32; 3]], new: &[[f32; 3]]) -> Self {
        let angle = |v: [f32; 2]| v[1].atan2(v[0]);
        let yaw = angle(across(motion, old)) - angle(across(motion, new));
        let (stood, stands) = (hips(motion, old), turn(yaw, hips(motion, new)));
        Self { yaw, shift: [stood[0] - stands[0], stood[1] - stands[1]] }
    }

    /// Lets the dancer drift back towards the middle of the floor.
    pub fn settle(&mut self, keep: f32) {
        self.shift = [self.shift[0] * keep, self.shift[1] * keep];
    }

    pub fn apply(&self, pose: &mut [[f32; 3]]) {
        for p in pose {
            let [x, z] = turn(self.yaw, [p[0], p[2]]);
            (p[0], p[2]) = (x + self.shift[0], z + self.shift[1]);
        }
    }
}
