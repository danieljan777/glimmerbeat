//! Joint positions over time, and the compact file they are bundled as.

use std::fmt;

const MAGIC: &[u8; 4] = b"GBM1";
pub(crate) const MAX_JOINTS: usize = 256;
pub(crate) const MAX_FRAMES: usize = 100_000;

#[derive(Debug, PartialEq)]
pub struct MotionError(pub(crate) &'static str);

impl fmt::Display for MotionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "bad motion data: {}", self.0)
    }
}

impl std::error::Error for MotionError {}

/// World space joint positions, parents before children.
#[derive(Debug, PartialEq)]
pub struct Motion {
    pub frame_time: f32,
    pub parents: Vec<Option<usize>>,
    pub names: Vec<String>,
    pub frames: Vec<Vec<[f32; 3]>>,
    /// Times of the dance steps, in seconds from the start.
    pub steps: Vec<f32>,
}

impl Motion {
    pub fn duration(&self) -> f32 {
        self.frames.len() as f32 * self.frame_time
    }

    /// The pose at time `t`, stopping at the last frame: clips do not loop cleanly.
    pub fn sample_held(&self, t: f32, out: &mut Vec<[f32; 3]>) {
        self.sample(t.clamp(0.0, (self.frames.len() - 1) as f32 * self.frame_time), out);
    }

    /// The pose at time `t`, interpolated and looped.
    pub fn sample(&self, t: f32, out: &mut Vec<[f32; 3]>) {
        let n = self.frames.len();
        let at = (t / self.frame_time).rem_euclid(n as f32);
        let first = (at as usize).min(n - 1);
        let mix = at - first as f32;
        let (a, b) = (&self.frames[first], &self.frames[(first + 1) % n]);
        out.clear();
        out.extend(a.iter().zip(b).map(|(a, b)| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * mix)));
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        let count = |out: &mut Vec<u8>, n: usize| out.extend((n as u32).to_le_bytes());
        out.extend(self.frame_time.to_le_bytes());
        count(&mut out, self.parents.len());
        for (parent, name) in self.parents.iter().zip(&self.names) {
            count(&mut out, parent.map_or(0, |p| p + 1));
            count(&mut out, name.len());
            out.extend(name.as_bytes());
        }
        count(&mut out, self.steps.len());
        self.steps.iter().for_each(|s| out.extend(s.to_le_bytes()));
        count(&mut out, self.frames.len());
        for value in self.frames.iter().flatten().flatten() {
            out.extend(value.to_le_bytes());
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, MotionError> {
        let mut r = Reader(bytes);
        if r.take(4)? != MAGIC {
            return Err(MotionError("not a motion file"));
        }
        let frame_time = r.float()?;
        let joints = r.count(MAX_JOINTS)?;
        let (mut parents, mut names) = (Vec::new(), Vec::new());
        for i in 0..joints {
            let parent = r.count(i)?;
            parents.push(parent.checked_sub(1));
            let len = r.count(64)?;
            let name = std::str::from_utf8(r.take(len)?).map_err(|_| MotionError("joint name"))?;
            names.push(name.to_owned());
        }
        let steps = (0..r.count(MAX_FRAMES)?).map(|_| r.float()).collect::<Result<_, _>>()?;
        let mut frames = Vec::new();
        for _ in 0..r.count(MAX_FRAMES)? {
            let mut frame = Vec::with_capacity(joints);
            for _ in 0..joints {
                frame.push([r.float()?, r.float()?, r.float()?]);
            }
            frames.push(frame);
        }
        if !r.0.is_empty() {
            return Err(MotionError("trailing bytes"));
        }
        Self { frame_time, parents, names, frames, steps }.checked()
    }

    /// Rejects anything `sample` could not play.
    pub(crate) fn checked(self) -> Result<Self, MotionError> {
        if self.parents.is_empty() || self.frames.is_empty() {
            return Err(MotionError("no joints or no frames"));
        }
        if !(self.frame_time.is_finite() && self.frame_time > 0.0) {
            return Err(MotionError("frame time"));
        }
        Ok(self)
    }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], MotionError> {
        let (head, rest) = self.0.split_at_checked(n).ok_or(MotionError("cut short"))?;
        self.0 = rest;
        Ok(head)
    }

    fn word(&mut self) -> Result<[u8; 4], MotionError> {
        Ok(self.take(4)?.try_into().expect("four bytes were taken"))
    }

    fn count(&mut self, max: usize) -> Result<usize, MotionError> {
        let n = u32::from_le_bytes(self.word()?) as usize;
        if n <= max { Ok(n) } else { Err(MotionError("a count is too large")) }
    }

    fn float(&mut self) -> Result<f32, MotionError> {
        let v = f32::from_le_bytes(self.word()?);
        if v.is_finite() { Ok(v) } else { Err(MotionError("not a finite number")) }
    }
}
