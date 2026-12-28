//! Live audio output engine backed by `cpal` on native/Android targets, with
//! graceful null-sink fallback on headless machines and a zero-dep stub on wasm32.
//!
//! Startup is non-blocking: `AudioEngine::new()` opens the hardware stream
//! immediately with an empty [`TrackBank`] so SFX, loops, and speech work right
//! away, and spawns a single low-priority background thread that renders the
//! 6 music tracks in priority order (checking cancellation every 128 frames).

use std::sync::Arc;

use crate::clips::ClipBank;
use crate::mixer::AudioCommand;
use crate::music_ctrl::TrackBank;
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
///
/// Field drop order is strictly `_stream` -> `_worker` -> `producer` -> `bank`
/// (and reinforced in `Drop`), guaranteeing that the audio callback stops before
/// the worker joins and that the final `Arc<TrackBank>` and `Arc<RingInner>`
/// drops always run on the main thread (never on the audio callback thread).
pub struct AudioEngine {
    #[cfg(not(target_arch = "wasm32"))]
    _stream: Option<cpal::Stream>,
    #[cfg(not(target_arch = "wasm32"))]
    _worker: Option<std::thread::JoinHandle<()>>,
    producer: RingProducer<AudioCommand, 256>,
    bank: Arc<TrackBank>,
    clips: Arc<ClipBank>,
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.bank.request_stop();
        self.clips.request_stop();
        #[cfg(not(target_arch = "wasm32"))]
        {
            // 1. Stop and drop the cpal stream FIRST while `self.bank` and
            //    `self.producer` are still held on the main thread so the audio
            //    callback never runs a final `Arc` drop / deallocation.
            drop(self._stream.take());
            // 2. Join the background music render worker SECOND; `bank.stop`
            //    aborts any in-progress track within one 128-frame block.
            if let Some(worker) = self._worker.take() {
                let _ = worker.join();
            }
        }
        // 3. `self.producer` and `self.bank` drop after this method returns on
        //    the main thread, freeing all `TrackBuf` allocations safely.
    }
}

impl AudioEngine {
    /// Creates the audio engine immediately without blocking on music rendering,
    /// opening a 48 kHz stereo output stream (AAudio on Android, default host on
    /// desktop) and spawning a single low-priority background music render thread.
    /// Falls back to a null sink if no output device is available.
    pub fn new() -> Self {
        Self::with_clip_slots(vp_sim::lines::ALL.len())
    }

    /// Creates the audio engine with a [`ClipBank`] sized for `lines` script entries.
    pub fn with_clip_slots(lines: usize) -> Self {
        Self::with_clips(Arc::new(ClipBank::new(lines)))
    }

    /// Creates the audio engine using an existing [`ClipBank`].
    pub fn with_clips(clips: Arc<ClipBank>) -> Self {
        let (producer, consumer) = ring_buffer::<AudioCommand, 256>();
        let bank = Arc::new(TrackBank::new());

        #[cfg(not(target_arch = "wasm32"))]
        let (_stream, _worker) =
            match start_cpal_stream(consumer, Arc::clone(&bank), Arc::clone(&clips)) {
                Some((stream, sample_rate)) => {
                    let worker = spawn_render_worker(Arc::clone(&bank), sample_rate).ok();
                    (Some(stream), worker)
                }
                None => (None, None),
            };
        #[cfg(target_arch = "wasm32")]
        let _ = consumer;

        Self {
            #[cfg(not(target_arch = "wasm32"))]
            _stream,
            #[cfg(not(target_arch = "wasm32"))]
            _worker,
            producer,
            bank,
            clips,
        }
    }

    /// The recorded lines' bank: hand it to
    /// [`crate::clips::spawn_clip_loader`] to fill, and to the client to
    /// know which lines have a clip.
    pub fn clip_bank(&self) -> &Arc<ClipBank> {
        &self.clips
    }

    /// Sends a command to the audio thread without blocking or allocating.
    /// Updates the background music render priority lock-free on `SetMusic`.
    /// Returns `true` if queued, or `false` if the ring buffer is full.
    #[inline]
    pub fn push(&mut self, cmd: AudioCommand) -> bool {
        if let AudioCommand::SetMusic { area, mood } = cmd {
            self.bank.set_priority(area, mood);
        }
        self.producer.push(cmd).is_ok()
    }

    /// Alias for [`AudioEngine::push`].
    #[inline]
    pub fn send(&mut self, cmd: AudioCommand) -> bool {
        self.push(cmd)
    }

    /// Returns a reference to the shared asynchronous music [`TrackBank`].
    pub fn track_bank(&self) -> &Arc<TrackBank> {
        &self.bank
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

/// Spawns the low-priority background worker thread that populates `bank` at
/// `sample_rate`, prioritizing `bank.priority_slot()` and aborting promptly
/// whenever `bank.request_stop()` is called.
#[cfg(not(target_arch = "wasm32"))]
pub fn spawn_render_worker(
    bank: Arc<TrackBank>,
    sample_rate: u32,
) -> std::io::Result<std::thread::JoinHandle<()>> {
    std::thread::Builder::new()
        .name("vp-music-render".to_owned())
        .spawn(move || {
            lower_thread_priority();
            while !bank.is_stopped() {
                let Some(slot) = bank.next_unrendered_slot() else {
                    break;
                };
                let Some(buf) =
                    crate::music_ctrl::render_slot(slot, sample_rate, Some(bank.stop_flag()))
                else {
                    // Cancelled mid-render via `bank.stop`.
                    break;
                };
                bank.publish(slot, buf);
            }
        })
}

#[cfg(any(target_os = "linux", target_os = "android"))]
pub(crate) fn lower_thread_priority() {
    unsafe extern "C" {
        fn nice(inc: core::ffi::c_int) -> core::ffi::c_int;
    }
    // SAFETY: `nice(10)` only adjusts POSIX scheduling niceness for the calling
    // thread/process and has no memory-safety preconditions; errors are ignored.
    unsafe {
        let _ = nice(10);
    }
}

#[cfg(all(
    not(target_arch = "wasm32"),
    not(any(target_os = "linux", target_os = "android"))
))]
pub(crate) fn lower_thread_priority() {}

/// The output's buffer, in frames. Android's AAudio picks well by itself.
/// On Linux the default is whatever ALSA's device says, and through
/// PipeWire's ALSA device that starved the stream: measured on a Quest 1
/// running SteamOS (2026-12-27, a recording of the output), 8 ms of
/// silence every 40 ms with the default and with 512 frames, none with
/// 1024 or 2048. So 1024 (21 ms) where the device takes it.
#[cfg(not(target_arch = "wasm32"))]
fn buffer_size(device: &cpal::Device) -> cpal::BufferSize {
    use cpal::traits::DeviceTrait;
    const LINUX_FRAMES: u32 = 1024;
    let takes = |frames: u32| {
        device
            .default_output_config()
            .is_ok_and(|c| match c.buffer_size() {
                cpal::SupportedBufferSize::Range { min, max } => (*min..=*max).contains(&frames),
                cpal::SupportedBufferSize::Unknown => false,
            })
    };
    if cfg!(target_os = "linux") && takes(LINUX_FRAMES) {
        cpal::BufferSize::Fixed(LINUX_FRAMES)
    } else {
        cpal::BufferSize::Default
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn start_cpal_stream(
    consumer: RingConsumer<AudioCommand, 256>,
    bank: Arc<TrackBank>,
    clips: Arc<ClipBank>,
) -> Option<(cpal::Stream, u32)> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{SampleFormat, StreamConfig};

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

    let sample_rate = config.sample_rate;
    let config = StreamConfig {
        channels: config.channels,
        sample_rate,
        buffer_size: buffer_size(&device),
    };
    let channels = config.channels.max(1) as usize;

    // Build the mixer immediately with the shared `TrackBank` so SFX work right
    // away while music tracks render asynchronously on the background thread.
    let mixer = Mixer::with_track_bank(sample_rate, bank).with_clips(clips);

    let stream = match sample_format {
        SampleFormat::F32 => build_typed_stream::<f32>(&device, config, channels, mixer, consumer),
        SampleFormat::I16 => build_typed_stream::<i16>(&device, config, channels, mixer, consumer),
        SampleFormat::U16 => build_typed_stream::<u16>(&device, config, channels, mixer, consumer),
        _ => return None,
    }?;

    if stream.play().is_err() {
        return None;
    }
    Some((stream, sample_rate))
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
