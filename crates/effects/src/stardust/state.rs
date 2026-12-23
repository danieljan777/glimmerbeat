//! What changes from frame to frame: the clip being danced, the trail and the light.

use super::body::{Body, Particle, Trail};
use super::{Clip, DanceState, Motion, MotionError, Placement, Show};
use glimmerbeat_analysis::AudioFeatures;
use std::f32::consts::TAU;

/// Seconds for the camera to circle the dancer once.
const ORBIT: f32 = 40.0;
const TRAIL_TIME: f32 = 0.12;
/// How lazily the camera follows the dancer across the floor.
const FOLLOW_TIME: f32 = 0.5;
/// How slowly a clip that started off centre slides back to the middle.
const SETTLE_TIME: f32 = 3.0;

pub(crate) struct StardustState {
    pub(crate) motions: Vec<Motion>,
    seed: u64,
    dance: DanceState,
    /// Which clip `placement` belongs to, and where the one before it was danced.
    clip: usize,
    placement: Placement,
    before: Placement,
    /// The pose of the clip being faded out.
    leaving: Vec<[f32; 3]>,
    pub(crate) orbit: f32,
    pub(crate) hue: f32,
    /// The point of the floor (x, z) the camera looks at.
    pub(crate) focus: [f32; 2],
    hips: usize,
    joints: Vec<[f32; 3]>,
    trail: Trail,
    pub(crate) body: Body,
    pub(crate) show: Show,
    /// Joints that throw sparks: hands and head.
    sources: [usize; 3],
}

impl StardustState {
    pub(crate) fn new(clips: &[&[u8]], count: usize, seed: u64) -> Result<Self, MotionError> {
        let motions = clips.iter().map(|c| Motion::decode(c)).collect::<Result<Vec<_>, _>>()?;
        let first = motions.first().ok_or(MotionError("no clips"))?;
        let body = Body::new(first, count, seed);
        let mut joints = Vec::new();
        first.sample(0.0, &mut joints);
        let trail = body.rest(&joints);
        let dance = DanceState::new(motions.iter().map(Clip::of).collect(), seed);
        let find = |name: &str| first.names.iter().position(|n| n == name).unwrap_or(0);
        let sources = [find("LeftHand"), find("RightHand"), find("Head")];
        let show = Show::new(seed);
        let hips = find("Hips");
        let focus = [joints[hips][0], joints[hips][2]];
        Ok(Self { focus, hips, show, sources, motions, seed, dance, clip: 0, placement: Placement::default(), before: Placement::default(), leaving: Vec::new(), orbit: 0.0, hue: 210.0, joints, trail, body })
    }

    pub(crate) fn resize(&mut self, count: usize) {
        self.body = Body::new(&self.motions[0], count, self.seed);
    }

    pub(crate) fn update(&mut self, features: &AudioFeatures, dt: f32) {
        let dt = dt.clamp(0.0, 0.1);
        self.dance.update(features, dt);
        self.orbit = (self.orbit + dt * TAU / ORBIT) % TAU;
        let goal = 200.0 + 140.0 * features.tone;
        self.hue += (goal - self.hue) * (1.0 - (-dt / 4.0).exp());
        self.motions[self.dance.clip()].sample(self.dance.time(), &mut self.joints);
        let leaving = self.dance.blend();
        if let Some((clip, time, _)) = leaving {
            self.motions[clip].sample_held(time, &mut self.leaving);
        }
        if self.dance.clip() != self.clip && leaving.is_some() {
            // The new clip starts where, and facing as, the old one has got to.
            self.before = self.placement;
            self.before.apply(&mut self.leaving);
            self.placement = Placement::matching(&self.motions[0], &self.leaving, &self.joints);
            self.clip = self.dance.clip();
        } else if leaving.is_some() {
            self.before.apply(&mut self.leaving);
        }
        self.placement.settle((-dt / SETTLE_TIME).exp());
        self.placement.apply(&mut self.joints);
        if let Some((_, _, weight)) = leaving {
            // Eased at both ends, so the change is not felt as a jerk.
            let weight = weight * weight * (3.0 - 2.0 * weight);
            for (joint, old) in self.joints.iter_mut().zip(&self.leaving) {
                joint.iter_mut().zip(old).for_each(|(new, old)| *new += (old - *new) * weight);
            }
        }
        let hips = self.joints[self.hips];
        let lag = 1.0 - (-dt / FOLLOW_TIME).exp();
        self.focus[0] += (hips[0] - self.focus[0]) * lag;
        self.focus[1] += (hips[2] - self.focus[1]) * lag;
        let target = self.body.rest(&self.joints);
        let follow = 1.0 - (-dt / TRAIL_TIME).exp();
        let approach = |a: &mut [f32; 3], b: [f32; 3]| {
            a.iter_mut().zip(b).for_each(|(a, b)| *a += (b - *a) * follow);
        };
        approach(&mut self.trail.hips, target.hips);
        approach(&mut self.trail.head, target.head);
        let sources = self.sources.map(|i| self.joints[i]);
        self.show.update(features, dt, &sources);
    }

    pub(crate) fn particles(&self, out: &mut Vec<Particle>) {
        self.body.place(&self.joints, &self.trail, out);
    }
}
