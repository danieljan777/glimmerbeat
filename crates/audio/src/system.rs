//! Capture through cpal. On Linux this is PipeWire: an input stream on the
//! default *output* device records what is being played.

use crate::{AudioError, AudioFormat, AudioSource, SourceEvent, SourceKind, downmix};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::mpsc;

struct CpalSource {
    format: AudioFormat,
    samples: rtrb::Consumer<f32>,
    events: mpsc::Receiver<SourceEvent>,
    interleaved: Vec<f32>,
    _stream: cpal::Stream,
}

fn failed(what: &str) -> impl Fn(cpal::Error) -> AudioError + '_ {
    move |e| AudioError(format!("{what}: {e}"))
}

pub fn open(kind: SourceKind) -> Result<Box<dyn AudioSource>, AudioError> {
    #[cfg(target_os = "linux")]
    let host = cpal::host_from_id(cpal::HostId::PipeWire).map_err(failed("PipeWire is unavailable"))?;
    #[cfg(not(target_os = "linux"))]
    let host = cpal::default_host();

    let (device, config) = match kind {
        SourceKind::System => {
            let device = host.default_output_device().ok_or_else(|| AudioError("no audio output".into()))?;
            let config = device.default_output_config().map_err(failed("cannot read the output format"))?;
            (device, config)
        }
        SourceKind::Microphone => {
            let device = host.default_input_device().ok_or_else(|| AudioError("no microphone".into()))?;
            let config = device.default_input_config().map_err(failed("cannot read the microphone format"))?;
            (device, config)
        }
    };
    let format = AudioFormat {
        sample_rate: match config.sample_rate() {
            0 => 48_000,
            rate => rate,
        },
        channels: config.channels().max(1),
    };

    // One second of room. The callback only copies, and drops what does not fit.
    let (mut producer, samples) = rtrb::RingBuffer::new(format.sample_rate as usize * usize::from(format.channels));
    let (send, events) = mpsc::channel();
    let stream = device
        .build_input_stream(
            cpal::StreamConfig {
                channels: format.channels,
                sample_rate: format.sample_rate,
                buffer_size: cpal::BufferSize::Default,
            },
            move |data: &[f32], _: &cpal::InputCallbackInfo| {
                for &sample in data {
                    if producer.push(sample).is_err() {
                        break;
                    }
                }
            },
            move |error: cpal::Error| {
                let event = match error.kind() {
                    cpal::ErrorKind::DeviceChanged => SourceEvent::Rerouted,
                    cpal::ErrorKind::Xrun | cpal::ErrorKind::RealtimeDenied => return,
                    _ => SourceEvent::Lost(error.to_string()),
                };
                // The receiver only disappears together with the stream.
                let _ = send.send(event);
            },
            None,
        )
        .map_err(failed("cannot capture audio"))?;
    stream.play().map_err(failed("cannot start capturing"))?;

    Ok(Box::new(CpalSource { format, samples, events, interleaved: Vec::new(), _stream: stream }))
}

impl AudioSource for CpalSource {
    fn format(&self) -> AudioFormat {
        self.format
    }

    fn read(&mut self, out: &mut Vec<f32>) {
        let channels = usize::from(self.format.channels);
        let whole = self.samples.slots() / channels * channels;
        self.interleaved.clear();
        self.interleaved.extend((0..whole).map_while(|_| self.samples.pop().ok()));
        downmix(&self.interleaved, self.format.channels, out);
    }

    fn poll_event(&mut self) -> Option<SourceEvent> {
        self.events.try_recv().ok()
    }
}
