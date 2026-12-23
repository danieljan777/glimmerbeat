//! Tempo and beat phase from the strength of bass attacks.

/// The attack strength is kept on a fixed grid, whatever the frame rate.
const STEP: f32 = 0.01;
const HISTORY: usize = 800;
const NEEDED: usize = 400;
const EVERY: usize = 50;
/// 180 to 70 BPM, in grid steps.
const LAGS: std::ops::RangeInclusive<usize> = 33..=86;
/// Share of the signal that has to repeat before a tempo is claimed.
const CONFIDENT: f32 = 0.3;
/// An attack this strong counts as a hit; drifting pads and held notes stay below.
const HIT: f32 = 0.25;
/// Fewer hits than this per second of history is not a rhythm (70 BPM is 1.17).
const HITS_PER_SECOND: f32 = 0.8;
/// Hits closer than this are one hit, in grid steps.
const HIT_GAP: usize = 20;
/// Gaps between beats can sound like silence; only a longer one forgets the tempo.
const FORGET_AFTER: f32 = 2.0;

pub(crate) struct Tempo {
    /// Ring of attack strengths, `head` is the oldest.
    grid: [f32; HISTORY],
    head: usize,
    filled: usize,
    since_estimate: usize,
    pending: f32,
    quiet_for: f32,
    waiting: f32,
    /// Beat length in seconds, 0 while unknown.
    period: f32,
    phase: f32,
}

impl Default for Tempo {
    fn default() -> Self {
        Self {
            grid: [0.0; HISTORY],
            head: 0,
            filled: 0,
            since_estimate: 0,
            pending: 0.0,
            quiet_for: 0.0,
            waiting: 0.0,
            period: 0.0,
            phase: 0.0,
        }
    }
}

impl Tempo {
    /// Returns (BPM or 0, phase within the beat).
    pub(crate) fn update(&mut self, attack: f32, silent: bool, dt: f32) -> (f32, f32) {
        self.quiet_for = if silent { self.quiet_for + dt } else { 0.0 };
        if self.quiet_for >= FORGET_AFTER {
            *self = Self::default();
            return (0.0, 0.0);
        }
        self.pending = self.pending.max(attack);
        self.waiting += dt;
        if self.period > 0.0 {
            self.phase = (self.phase + dt / self.period).fract();
        }
        while self.waiting >= STEP {
            self.waiting -= STEP;
            self.grid[self.head] = std::mem::take(&mut self.pending);
            self.head = (self.head + 1) % HISTORY;
            self.filled = (self.filled + 1).min(HISTORY);
            self.since_estimate += 1;
        }
        if self.since_estimate >= EVERY && self.filled >= NEEDED {
            self.since_estimate = 0;
            self.estimate();
        }
        let bpm = if self.period > 0.0 { 60.0 / self.period } else { 0.0 };
        (bpm, self.phase)
    }

    fn estimate(&mut self) {
        // Oldest first, smeared a little so that frame jitter does not matter.
        let raw: Vec<f32> = (HISTORY - self.filled..HISTORY).map(|i| self.grid[(self.head + i) % HISTORY]).collect();
        let (mut hits, mut last) = (0, None);
        for (i, _) in raw.iter().enumerate().filter(|(_, v)| **v >= HIT) {
            if last.is_none_or(|l| i - l >= HIT_GAP) {
                (hits, last) = (hits + 1, Some(i));
            }
        }
        if (hits as f32) < HITS_PER_SECOND * raw.len() as f32 * STEP {
            self.period = 0.0;
            return;
        }
        let mut signal = vec![0.0; raw.len()];
        for (i, &v) in raw.iter().enumerate().filter(|(_, v)| **v > 0.0) {
            for k in -3i32..=3 {
                if let Some(s) = signal.get_mut((i as i32 + k) as usize) {
                    *s += v * (4 - k.abs()) as f32 / 4.0;
                }
            }
        }
        let mean = signal.iter().sum::<f32>() / signal.len() as f32;
        let centred: Vec<f32> = signal.iter().map(|v| v - mean).collect();
        let correlate = |lag: usize| {
            let n = centred.len() - lag;
            centred[lag..].iter().zip(&centred).map(|(a, b)| a * b).sum::<f32>() / n as f32
        };
        let power = correlate(0);
        if power <= 0.0 {
            self.period = 0.0;
            return;
        }
        // Repeating after one and after two beats, leaning towards 120 BPM.
        let score = |lag: usize| {
            let octaves = (60.0 / (lag as f32 * STEP) / 120.0).log2();
            (correlate(lag) + 0.5 * correlate(2 * lag)) * (-0.5 * octaves * octaves).exp()
        };
        let best = LAGS.max_by(|&a, &b| score(a).total_cmp(&score(b))).expect("the range is not empty");
        if correlate(best) / power < CONFIDENT {
            self.period = 0.0;
            return;
        }
        // A parabola through the neighbours finds the peak between grid steps.
        let (left, mid, right) = (correlate(best - 1), correlate(best), correlate(best + 1));
        let bend = left - 2.0 * mid + right;
        let shift = if bend < 0.0 { (0.5 * (left - right) / bend).clamp(-0.5, 0.5) } else { 0.0 };
        let lag = best as f32 + shift;
        self.period = lag * STEP;

        // Where in the beat are we: the offset back from now that collects the most attack.
        let collected = |offset: usize| {
            (0..)
                .map(|k| offset + (k as f32 * lag).round() as usize)
                .take_while(|&back| back < signal.len())
                .map(|back| signal[signal.len() - 1 - back])
                .sum::<f32>()
        };
        let offset = (0..best).max_by(|&a, &b| collected(a).total_cmp(&collected(b))).unwrap_or(0);
        self.phase = (offset as f32 / lag).fract();
    }
}
