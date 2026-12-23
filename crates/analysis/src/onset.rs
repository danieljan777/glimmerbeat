//! Beat (bass spectral flux) and loudness surge detection.

use std::collections::VecDeque;

const MIN_BEAT_GAP: f64 = 0.12;
/// Attacks are measured over steps of this length, however often the screen asks,
/// so a beat is as strong at 144 Hz as at 60.
const STEP: f32 = 1.0 / 60.0;
const SURGE_COOLDOWN: f64 = 4.0;
const RECENT: f64 = 0.5;
const BEFORE: f64 = 4.0;

#[derive(Default)]
pub(crate) struct Onsets {
    now: f64,
    waiting: f32,
    bins: Vec<f32>,
    flux: VecDeque<(f64, f32)>,
    rms: VecDeque<(f64, f32)>,
    last_beat: Option<f64>,
    last_surge: Option<f64>,
    attack: f32,
}

fn mean(values: impl Iterator<Item = f32>) -> f32 {
    let (sum, n) = values.fold((0.0, 0u32), |(s, n), v| (s + v, n + 1));
    sum / n.max(1) as f32
}

impl Onsets {
    /// `bass_bins` are the bass magnitudes, `reference` the recent band peak.
    pub(crate) fn beat(&mut self, bass_bins: &[f32], reference: f32, dt: f32) -> f32 {
        self.now += dt as f64;
        self.waiting += dt;
        if self.waiting < STEP - 0.001 {
            return 0.0;
        }
        // A long frame counts as one step; what is left over carries to the next.
        self.waiting = (self.waiting - STEP).min(STEP);
        self.bins.resize(bass_bins.len(), 0.0);
        let rise: f32 =
            bass_bins.iter().zip(&self.bins).map(|(new, old)| (new - old).max(0.0).powi(2)).sum();
        self.bins.copy_from_slice(bass_bins);
        let flux = rise.sqrt() / reference.max(f32::MIN_POSITIVE);

        while self.flux.front().is_some_and(|&(t, _)| self.now - t > 1.0) {
            self.flux.pop_front();
        }
        let mut sorted: Vec<f32> = self.flux.iter().map(|&(_, v)| v).collect();
        sorted.sort_unstable_by(f32::total_cmp);
        let median = sorted.get(sorted.len() / 2).copied().unwrap_or(0.0);
        self.flux.push_back((self.now, flux));
        self.attack = (flux - median).max(0.0);

        let gap_ok = self.last_beat.is_none_or(|t| self.now - t >= MIN_BEAT_GAP);
        if gap_ok && flux > median * 1.5 + 0.25 {
            self.last_beat = Some(self.now);
            flux.min(1.0)
        } else {
            0.0
        }
    }

    /// How far the latest bass attack stands above the usual.
    pub(crate) fn attack(&self) -> f32 {
        self.attack
    }

    pub(crate) fn surge(&mut self, rms: f32, silence: f32) -> f32 {
        self.rms.push_back((self.now, rms));
        while self.rms.front().is_some_and(|&(t, _)| self.now - t > RECENT + BEFORE) {
            self.rms.pop_front();
        }
        let split = self.now - RECENT;
        // Needs at least two seconds of history to compare against.
        if self.rms.front().is_none_or(|&(t, _)| t > split - 2.0) {
            return 0.0;
        }
        let before = mean(self.rms.iter().filter(|(t, _)| *t <= split).map(|&(_, v)| v));
        let recent = mean(self.rms.iter().filter(|(t, _)| *t > split).map(|&(_, v)| v));
        let cooled = self.last_surge.is_none_or(|t| self.now - t >= SURGE_COOLDOWN);
        if cooled && before > silence && recent > before * 1.8 {
            self.last_surge = Some(self.now);
            ((recent / before - 1.0) / 2.0).clamp(0.5, 1.0)
        } else {
            0.0
        }
    }
}
