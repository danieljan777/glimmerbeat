//! Owns the audio source: opening, retrying, and turning samples into features.

use glimmerbeat_analysis::{Analyzer, AudioFeatures};
use glimmerbeat_audio::{AudioError, AudioSource, SourceEvent, SourceKind};

const RETRY_EVERY: f64 = 2.0;
/// With nothing playing the server may stop sending buffers altogether.
const STALLED_AFTER: f32 = 0.1;

pub type Opener = Box<dyn FnMut(SourceKind) -> Result<Box<dyn AudioSource>, AudioError>>;

#[derive(Clone, Debug, PartialEq)]
pub enum AudioStatus {
    Running(SourceKind),
    Retrying(SourceKind),
    Failed { kind: SourceKind, message: String },
}

pub struct AudioControl {
    opener: Opener,
    source: Option<Box<dyn AudioSource>>,
    analyzer: Analyzer,
    status: AudioStatus,
    samples: Vec<f32>,
    now: f64,
    next_try: f64,
    starved: f32,
    last_sample: f64,
}

impl AudioControl {
    /// Starts with what the computer is playing. The microphone is only ever
    /// opened through `select`.
    pub fn new(opener: Opener) -> Self {
        let mut control = Self {
            opener,
            source: None,
            analyzer: Analyzer::new(48_000),
            status: AudioStatus::Retrying(SourceKind::System),
            samples: Vec::new(),
            now: 0.0,
            next_try: 0.0,
            starved: 0.0,
            last_sample: 0.0,
        };
        control.open(SourceKind::System);
        control
    }

    pub fn select(&mut self, kind: SourceKind) {
        self.source = None;
        self.status = AudioStatus::Retrying(kind);
        self.open(kind);
    }

    fn open(&mut self, kind: SourceKind) {
        match (self.opener)(kind) {
            Ok(source) => {
                self.analyzer = Analyzer::new(source.format().sample_rate);
                self.source = Some(source);
                self.status = AudioStatus::Running(kind);
                self.starved = 0.0;
            }
            Err(error) => {
                self.analyzer = Analyzer::new(48_000);
                self.status = AudioStatus::Failed { kind, message: error.to_string() };
                self.next_try = self.now + RETRY_EVERY;
            }
        }
    }

    fn kind(&self) -> SourceKind {
        match self.status {
            AudioStatus::Running(kind) | AudioStatus::Retrying(kind) | AudioStatus::Failed { kind, .. } => kind,
        }
    }

    pub fn tick(&mut self, now: f64, dt: f32) -> AudioFeatures {
        self.now = now;
        let event = self.source.as_mut().and_then(|s| s.poll_event());
        if let Some(SourceEvent::Lost(_)) = event {
            self.source = None;
            self.analyzer = Analyzer::new(48_000);
            self.status = AudioStatus::Retrying(self.kind());
            self.next_try = now + RETRY_EVERY;
        }
        if self.source.is_none() && now >= self.next_try {
            self.open(self.kind());
        }
        if let Some(source) = &mut self.source {
            self.samples.clear();
            source.read(&mut self.samples);
            if self.samples.is_empty() {
                self.starved += dt;
                if self.starved > STALLED_AFTER {
                    let missing = (source.format().sample_rate as f32 * dt.clamp(0.0, 0.1)) as usize;
                    self.samples.resize(missing, 0.0);
                }
            } else {
                self.starved = 0.0;
                self.last_sample = now;
            }
            self.analyzer.push(&self.samples);
        }
        self.analyzer.update(dt)
    }

    pub fn status(&self) -> AudioStatus {
        self.status.clone()
    }

    /// Seconds since captured audio last arrived.
    pub fn sample_age(&self, now: f64) -> f64 {
        now - self.last_sample
    }
}
