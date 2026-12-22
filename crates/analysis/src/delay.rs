//! Holds features back so the picture can match late (Bluetooth) audio.

use crate::AudioFeatures;
use std::collections::VecDeque;

#[derive(Default)]
pub struct FeatureDelay {
    queue: VecDeque<(f64, AudioFeatures)>,
    current: AudioFeatures,
}

impl FeatureDelay {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, now: f64, features: AudioFeatures) {
        self.queue.push_back((now, features));
        // Never grows past what the longest delay setting could need.
        while self.queue.front().is_some_and(|&(t, _)| now - t > 2.0) {
            self.queue.pop_front();
        }
    }

    /// Newest features at least `delay` seconds old. Beats and surges from
    /// skipped frames are carried over, and each is reported exactly once.
    pub fn sample(&mut self, now: f64, delay: f64) -> AudioFeatures {
        let due = now - delay + 1e-9;
        let (mut beat, mut surge) = (0.0f32, 0.0f32);
        while self.queue.front().is_some_and(|&(t, _)| t <= due) {
            if let Some((_, f)) = self.queue.pop_front() {
                beat = beat.max(f.beat);
                surge = surge.max(f.surge);
                self.current = f;
            }
        }
        AudioFeatures { beat, surge, ..self.current }
    }
}
