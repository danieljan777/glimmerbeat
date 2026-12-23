//! Turns mono samples into per-frame audio features. No I/O, no platform code.

mod delay;
mod onset;
mod tempo;
pub use delay::FeatureDelay;

use onset::Onsets;
use tempo::Tempo;
use realfft::{RealFftPlanner, RealToComplex, num_complex::Complex};
use std::{f32::consts::TAU, sync::Arc};

const WINDOW: usize = 2048;
/// RMS below this (-60 dBFS) counts as silence and never raises the gain.
const SILENCE_RMS: f32 = 0.001;
const SILENCE_AFTER: f32 = 0.5;
const ATTACK: f32 = 0.02;
const RELEASE: f32 = 0.15;

const BANDS_HZ: [(f32, f32); 3] = [(20.0, 150.0), (150.0, 4000.0), (4000.0, 16000.0)];

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct AudioFeatures {
    pub bass: f32,
    pub mid: f32,
    pub high: f32,
    pub loudness: f32,
    /// Spectral centroid: 0 is a dark sound, 1 a bright one.
    pub tone: f32,
    pub beat: f32,
    pub surge: f32,
    pub silent: bool,
    /// Beats per minute, 0 while there is no clear rhythm.
    pub tempo: f32,
    /// Position within the beat, 0 on the beat.
    pub beat_phase: f32,
}

/// Highest value seen in roughly the last ten seconds.
#[derive(Default)]
struct RecentPeak {
    seconds: [f32; 10],
    elapsed: f32,
}

impl RecentPeak {
    fn update(&mut self, value: f32, dt: f32) -> f32 {
        self.elapsed += dt;
        if self.elapsed >= 1.0 {
            self.elapsed = 0.0;
            self.seconds.rotate_right(1);
            self.seconds[0] = 0.0;
        }
        self.seconds[0] = self.seconds[0].max(value);
        self.seconds.iter().copied().fold(0.0, f32::max)
    }
}

pub struct Analyzer {
    sample_rate: u32,
    ring: [f32; WINDOW],
    head: usize,
    window: [f32; WINDOW],
    fft: Arc<dyn RealToComplex<f32>>,
    input: Vec<f32>,
    spectrum: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
    band_peak: RecentPeak,
    rms_peak: RecentPeak,
    quiet_for: f32,
    onsets: Onsets,
    tempo: Tempo,
    bass_bins: Vec<f32>,
    out: AudioFeatures,
}

impl Analyzer {
    pub fn new(sample_rate: u32) -> Self {
        let fft = RealFftPlanner::<f32>::new().plan_fft_forward(WINDOW);
        Self {
            sample_rate,
            ring: [0.0; WINDOW],
            head: 0,
            window: std::array::from_fn(|i| 0.5 - 0.5 * (TAU * i as f32 / WINDOW as f32).cos()),
            input: fft.make_input_vec(),
            spectrum: fft.make_output_vec(),
            scratch: fft.make_scratch_vec(),
            fft,
            band_peak: RecentPeak::default(),
            rms_peak: RecentPeak::default(),
            quiet_for: SILENCE_AFTER,
            onsets: Onsets::default(),
            tempo: Tempo::default(),
            bass_bins: Vec::new(),
            out: AudioFeatures { silent: true, ..Default::default() },
        }
    }

    pub fn push(&mut self, mono: &[f32]) {
        for &s in mono {
            self.ring[self.head] = if s.is_finite() { s.clamp(-1.0, 1.0) } else { 0.0 };
            self.head = (self.head + 1) % WINDOW;
        }
    }

    pub fn update(&mut self, dt: f32) -> AudioFeatures {
        let dt = dt.clamp(0.0, 0.1);
        let mut power = 0.0;
        for i in 0..WINDOW {
            let s = self.ring[(self.head + i) % WINDOW];
            power += s * s;
            self.input[i] = s * self.window[i];
        }
        let rms = (power / WINDOW as f32).sqrt();
        self.fft
            .process_with_scratch(&mut self.input, &mut self.spectrum, &mut self.scratch)
            .expect("buffers come from the same plan");

        let audible = rms >= SILENCE_RMS;
        self.quiet_for = if audible { 0.0 } else { (self.quiet_for + dt).min(SILENCE_AFTER) };

        let bin_hz = self.sample_rate as f32 / WINDOW as f32;
        let (low, high) = BANDS_HZ[0];
        self.bass_bins.clear();
        self.bass_bins.extend(
            (self.spectrum.iter().enumerate().skip(1))
                .filter(|&(i, _)| (low..high).contains(&(i as f32 * bin_hz)))
                .map(|(_, c)| c.norm()),
        );
        let mut band_ref = 0.0;

        let mut target = [0.0f32; 5]; // bass, mid, high, loudness, tone
        if audible {
            let mut bands = [0.0f32; 3];
            let (mut weighted, mut total) = (0.0f32, 0.0f32);
            for (i, c) in self.spectrum.iter().enumerate().skip(1) {
                let (hz, p) = (i as f32 * bin_hz, c.norm_sqr());
                weighted += hz * p;
                total += p;
                if let Some(b) = BANDS_HZ.iter().position(|&(lo, hi)| hz >= lo && hz < hi) {
                    bands[b] += p;
                }
            }
            let bands = bands.map(f32::sqrt);
            band_ref = self.band_peak.update(bands.into_iter().fold(0.0, f32::max), dt);
            let rms_ref = self.rms_peak.update(rms, dt);
            for (t, b) in target.iter_mut().zip(bands) {
                *t = b / band_ref.max(f32::MIN_POSITIVE);
            }
            target[3] = rms / rms_ref.max(SILENCE_RMS);
            let centroid = (weighted / total.max(f32::MIN_POSITIVE)).max(1.0);
            target[4] = (centroid / 100.0).log2() / 80.0f32.log2();
        }

        let silent = self.quiet_for >= SILENCE_AFTER;
        // Inaudible frames still advance the detectors' clocks.
        let reference = if audible { band_ref } else { f32::INFINITY };
        let beat = self.onsets.beat(&self.bass_bins, reference, dt);
        let surge = self.onsets.surge(rms, SILENCE_RMS);
        let o = &mut self.out;
        for (value, t) in [&mut o.bass, &mut o.mid, &mut o.high, &mut o.loudness, &mut o.tone].into_iter().zip(target) {
            let t = t.clamp(0.0, 1.0);
            let tau = if t > *value { ATTACK } else { RELEASE };
            *value += (t - *value) * (1.0 - (-dt / tau).exp());
            if silent && *value < 0.01 {
                *value = 0.0;
            }
        }
        o.silent = silent;
        o.beat = beat;
        o.surge = surge;
        (o.tempo, o.beat_phase) = self.tempo.update(self.onsets.attack(), silent, dt);
        *o
    }
}
