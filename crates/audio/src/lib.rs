//! Audio capture. The only crate with platform-specific audio code.

mod system;
pub use system::open;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceKind {
    /// Whatever the computer is playing.
    System,
    /// Only ever opened when the user asks for it.
    Microphone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AudioFormat {
    pub sample_rate: u32,
    pub channels: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SourceEvent {
    Rerouted,
    Lost(String),
}

#[derive(Debug)]
pub struct AudioError(pub String);

impl std::fmt::Display for AudioError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for AudioError {}

pub trait AudioSource {
    fn format(&self) -> AudioFormat;
    /// Appends everything captured since the last call, as mono.
    fn read(&mut self, out: &mut Vec<f32>);
    fn poll_event(&mut self) -> Option<SourceEvent>;
}

/// Averages interleaved channels. A trailing partial frame is dropped.
pub fn downmix(interleaved: &[f32], channels: u16, out: &mut Vec<f32>) {
    let channels = usize::from(channels.max(1));
    out.extend(interleaved.chunks_exact(channels).map(|f| f.iter().sum::<f32>() / channels as f32));
}
