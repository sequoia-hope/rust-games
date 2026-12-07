//! Live audio output engine backed by `cpal` on native/Android targets, with
//! graceful null-sink fallback on headless machines and a zero-dep stub on wasm32.

use crate::mixer::AudioCommand;
use crate::ring::{RingProducer, ring_buffer};

#[cfg(not(target_arch = "wasm32"))]
use crate::mixer::{BLOCK_FRAMES, Mixer, SAMPLE_RATE};
#[cfg(not(target_arch = "wasm32"))]
use crate::ring::RingConsumer;

/// Live audio engine handle owned by the game thread.
///
/// Commands are forwarded over a lock-free SPSC ring buffer (`N = 256`) to the
/// real-time audio callback. If no audio output device is available (for example
/// on headless CI Linux), `AudioEngine::new()` gracefully falls back to a silent
/// null sink without error or panic.
pub struct AudioEngine {
    producer: RingProducer<AudioCommand, 256>,
    #[cfg(not(target_arch = "wasm32"))]
    _stream: Option<cpal::Stream>,
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioEngine {
    /// Creates the audio engine, pre-generating music off the audio thread and
    /// opening a 48 kHz stereo output stream (AAudio on Android, default host on
    /// desktop). Falls back to a null sink if no output device is available.
    pub fn new() -> Self {
        let (producer, consumer) = ring_buffer::<AudioCommand, 256>();
        #[cfg(not(target_arch = "wasm32"))]
        let stream = start_cpal_stream(consumer);
        #[cfg(target_arch = "wasm32")]
        let _ = consumer;

        Self {
            producer,
            #[cfg(not(target_arch = "wasm32"))]
            _stream: stream,
        }
    }

    /// Sends a command to the audio thread without blocking or allocating.
    /// Returns `true` if queued, or `false` if the ring buffer is full.
    #[inline]
    pub fn push(&mut self, cmd: AudioCommand) -> bool {
        self.producer.push(cmd).is_ok()
    }

    /// Alias for [`AudioEngine::push`].
    #[inline]
    pub fn send(&mut self, cmd: AudioCommand) -> bool {
        self.push(cmd)
    }

    /// Returns `true` if a live hardware output stream is active, or `false` if
    /// running on the null-sink fallback.
    pub fn is_live(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self._stream.is_some()
        }
        #[cfg(target_arch = "wasm32")]
        {
            false
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn start_cpal_stream(consumer: RingConsumer<AudioCommand, 256>) -> Option<cpal::Stream> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{BufferSize, SampleFormat, StreamConfig};

    let host = cpal::default_host();
    let device = host.default_output_device()?;

    // Prefer 48 kHz stereo (F32 then I16) if supported; otherwise fall back to
    // the device's default output configuration and match its sample rate.
    let (config, sample_format): (StreamConfig, SampleFormat) =
        match device.supported_output_configs() {
            Ok(configs) => {
                let all: Vec<_> = configs.collect();
                let pick = |fmt: SampleFormat| {
                    all.iter()
                        .find(|c| {
                            c.channels() == 2
                                && c.sample_format() == fmt
                                && c.min_sample_rate() <= SAMPLE_RATE
                                && c.max_sample_rate() >= SAMPLE_RATE
                        })
                        .cloned()
                };
                if let Some(range) = pick(SampleFormat::F32) {
                    (
                        range.with_sample_rate(SAMPLE_RATE).into(),
                        SampleFormat::F32,
                    )
                } else if let Some(range) = pick(SampleFormat::I16) {
                    (
                        range.with_sample_rate(SAMPLE_RATE).into(),
                        SampleFormat::I16,
                    )
                } else {
                    let default_cfg = device.default_output_config().ok()?;
                    let fmt = default_cfg.sample_format();
                    (default_cfg.into(), fmt)
                }
            }
            Err(_) => {
                let default_cfg = device.default_output_config().ok()?;
                let fmt = default_cfg.sample_format();
                (default_cfg.into(), fmt)
            }
        };

    let config = StreamConfig {
        channels: config.channels,
        sample_rate: config.sample_rate,
        buffer_size: BufferSize::Default,
    };
    let channels = config.channels.max(1) as usize;

    // Pre-generate music and build the mixer OFF the audio thread before moving
    // ownership into the callback closure.
    let mixer = Mixer::with_sample_rate(config.sample_rate);

    let stream = match sample_format {
        SampleFormat::F32 => build_typed_stream::<f32>(&device, config, channels, mixer, consumer),
        SampleFormat::I16 => build_typed_stream::<i16>(&device, config, channels, mixer, consumer),
        SampleFormat::U16 => build_typed_stream::<u16>(&device, config, channels, mixer, consumer),
        _ => return None,
    }?;

    if stream.play().is_err() {
        return None;
    }
    Some(stream)
}

#[cfg(not(target_arch = "wasm32"))]
fn build_typed_stream<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    channels: usize,
    mut mixer: Mixer,
    mut consumer: RingConsumer<AudioCommand, 256>,
) -> Option<cpal::Stream>
where
    T: cpal::SizedSample + cpal::FromSample<f32>,
{
    use cpal::traits::DeviceTrait;

    let mut stereo_buf = [0.0f32; BLOCK_FRAMES * 2];

    device
        .build_output_stream(
            config,
            move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
                // Drain lock-free command ring (zero alloc, zero mutex).
                while let Some(cmd) = consumer.pop() {
                    mixer.apply_command(cmd);
                }

                let total_frames = out.len() / channels;
                let mut offset = 0;
                while offset < total_frames {
                    let frames = (total_frames - offset).min(BLOCK_FRAMES);
                    mixer.mix_block(&mut stereo_buf[..frames * 2]);
                    for i in 0..frames {
                        let l = stereo_buf[i * 2];
                        let r = stereo_buf[i * 2 + 1];
                        let base = (offset + i) * channels;
                        if channels == 1 {
                            out[base] = T::from_sample((l + r) * 0.5);
                        } else {
                            out[base] = T::from_sample(l);
                            out[base + 1] = T::from_sample(r);
                            for ch in 2..channels {
                                out[base + ch] = T::EQUILIBRIUM;
                            }
                        }
                    }
                    offset += frames;
                }
            },
            |_err| {
                // Audio error callback must never panic or allocate.
            },
            None,
        )
        .ok()
}
