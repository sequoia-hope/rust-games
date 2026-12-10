//! Audio engine for the VR Interaction Playground: lock-free SPSC ring buffer,
//! procedural SFX / ambient loops / character voices, procedural music wrapper
//! over `crates/music`, offline WAV renderer, and `cpal` output stream.

pub mod clips;
pub mod mixer;
pub mod music_ctrl;
pub mod output;
pub mod ring;
pub mod sfx;

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

pub use clips::{Clip, ClipBank, decode_ima_wav, load_clips_for};
pub use mixer::{
    AudioCommand, BLOCK_FRAMES, MAX_LOOP_SLOTS, MAX_SFX_VOICES, Mixer, OfflineMixer, SAMPLE_RATE,
};
pub use music_ctrl::{AreaMusic, MusicController, MusicMood, TrackBank, TrackBuf};
pub use output::AudioEngine;
pub use ring::{RingConsumer, RingProducer, ring_buffer};
pub use sfx::{ALL_SOUNDS, CharacterVoice, LoopKind, SoundId, event_to_sound};

/// Minimum floor in dBFS returned for silence.
const SILENCE_DBFS: f32 = -120.0;

/// Measures `(rms_dbfs, peak_dbfs)` of an interleaved stereo `f32` buffer.
///
/// Silent buffers return `(-120.0, -120.0)`.
pub fn measure_dbfs(stereo_interleaved: &[f32]) -> (f32, f32) {
    if stereo_interleaved.is_empty() {
        return (SILENCE_DBFS, SILENCE_DBFS);
    }
    let mut sum_sq = 0.0f64;
    let mut peak = 0.0f32;
    for &s in stereo_interleaved {
        let a = s.abs();
        if a > peak {
            peak = a;
        }
        let d = s as f64;
        sum_sq += d * d;
    }
    let rms = (sum_sq / stereo_interleaved.len() as f64).sqrt() as f32;
    let to_db = |amp: f32| -> f32 {
        if amp <= 1e-6 {
            SILENCE_DBFS
        } else {
            20.0 * amp.log10()
        }
    };
    (to_db(rms), to_db(peak))
}

/// Writes interleaved stereo `f32` samples (`[-1.0, 1.0]`) to a 16-bit PCM WAV file.
pub fn write_wav(path: &Path, sample_rate: u32, stereo_interleaved: &[f32]) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create wav parent dir: {e}"))?;
    }
    let file = File::create(path).map_err(|e| format!("failed to create wav file: {e}"))?;
    let mut w = BufWriter::new(file);

    let channels: u16 = 2;
    let bits_per_sample: u16 = 16;
    let bytes_per_sample = (bits_per_sample / 8) as u32;
    let frames = (stereo_interleaved.len() / 2) as u32;
    let data_bytes = frames
        .checked_mul(channels as u32 * bytes_per_sample)
        .ok_or_else(|| "wav buffer too large".to_owned())?;
    let riff_size = 36u32
        .checked_add(data_bytes)
        .ok_or_else(|| "wav size overflow".to_owned())?;
    let byte_rate = sample_rate * channels as u32 * bytes_per_sample;
    let block_align = channels * (bits_per_sample / 8);

    let write_all = |w: &mut BufWriter<File>, bytes: &[u8]| -> Result<(), String> {
        w.write_all(bytes)
            .map_err(|e| format!("wav write error: {e}"))
    };

    write_all(&mut w, b"RIFF")?;
    write_all(&mut w, &riff_size.to_le_bytes())?;
    write_all(&mut w, b"WAVE")?;
    write_all(&mut w, b"fmt ")?;
    write_all(&mut w, &16u32.to_le_bytes())?;
    write_all(&mut w, &1u16.to_le_bytes())?; // PCM
    write_all(&mut w, &channels.to_le_bytes())?;
    write_all(&mut w, &sample_rate.to_le_bytes())?;
    write_all(&mut w, &byte_rate.to_le_bytes())?;
    write_all(&mut w, &block_align.to_le_bytes())?;
    write_all(&mut w, &bits_per_sample.to_le_bytes())?;
    write_all(&mut w, b"data")?;
    write_all(&mut w, &data_bytes.to_le_bytes())?;

    for &s in &stereo_interleaved[..frames as usize * 2] {
        let clamped = s.clamp(-1.0, 1.0);
        let pcm = (clamped * 32767.0).round() as i16;
        write_all(&mut w, &pcm.to_le_bytes())?;
    }
    w.flush().map_err(|e| format!("wav flush error: {e}"))
}

#[cfg(test)]
mod tests {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use glam::Vec3;

    use super::*;

    struct CountingAlloc;

    static TRACK_ALLOCS: AtomicBool = AtomicBool::new(false);
    static ALLOC_COUNT: AtomicUsize = AtomicUsize::new(0);
    static DEALLOC_COUNT: AtomicUsize = AtomicUsize::new(0);
    static ALLOC_TEST_GUARD: std::sync::Mutex<()> = std::sync::Mutex::new(());

    // SAFETY: Delegates directly to the system allocator and increments
    // lock-free atomic counters only when tracking is enabled (never calls TLS
    // or re-enters the allocator).
    unsafe impl GlobalAlloc for CountingAlloc {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            if TRACK_ALLOCS.load(Ordering::Relaxed) {
                ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
            }
            unsafe { System.alloc(layout) }
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            if TRACK_ALLOCS.load(Ordering::Relaxed) {
                DEALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
            }
            unsafe { System.dealloc(ptr, layout) }
        }

        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            if TRACK_ALLOCS.load(Ordering::Relaxed) {
                ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
            }
            unsafe { System.realloc(ptr, layout, new_size) }
        }
    }

    #[global_allocator]
    static GLOBAL_ALLOC: CountingAlloc = CountingAlloc;

    fn count_allocs_and_deallocs<F: FnOnce()>(f: F) -> (usize, usize) {
        let _guard = ALLOC_TEST_GUARD
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        ALLOC_COUNT.store(0, Ordering::SeqCst);
        DEALLOC_COUNT.store(0, Ordering::SeqCst);
        TRACK_ALLOCS.store(true, Ordering::SeqCst);
        f();
        TRACK_ALLOCS.store(false, Ordering::SeqCst);
        (
            ALLOC_COUNT.load(Ordering::SeqCst),
            DEALLOC_COUNT.load(Ordering::SeqCst),
        )
    }

    #[test]
    fn audio_ring_lock_free_and_zero_alloc() {
        // 1. Exact capacity, FIFO ordering, wraparound, and zero heap allocations/deallocations on push/pop.
        let (mut prod, mut cons) = ring_buffer::<u32, 16>();
        let (allocs, deallocs) = count_allocs_and_deallocs(|| {
            for round in 0..200u32 {
                for i in 0..16u32 {
                    assert!(prod.push(round * 100 + i).is_ok());
                }
                assert!(prod.push(999_999).is_err());
                for i in 0..16u32 {
                    assert_eq!(cons.pop(), Some(round * 100 + i));
                }
                assert_eq!(cons.pop(), None);
            }
        });
        assert_eq!(
            allocs, 0,
            "ring push/pop must perform zero heap allocations"
        );
        assert_eq!(
            deallocs, 0,
            "ring push/pop must perform zero heap deallocations"
        );

        // 2. Clean Drop of unpopped items when both halves drop.
        let drops = Arc::new(AtomicUsize::new(0));
        struct DropTrack(Arc<AtomicUsize>);
        impl Drop for DropTrack {
            fn drop(&mut self) {
                self.0.fetch_add(1, Ordering::SeqCst);
            }
        }
        {
            let (mut p, mut c) = ring_buffer::<DropTrack, 8>();
            for _ in 0..6 {
                assert!(p.push(DropTrack(Arc::clone(&drops))).is_ok());
            }
            // Pop 2 items (dropped immediately), leave 4 in the ring.
            drop(c.pop());
            drop(c.pop());
            assert_eq!(drops.load(Ordering::SeqCst), 2);
        }
        assert_eq!(
            drops.load(Ordering::SeqCst),
            6,
            "RingInner::drop must drop all remaining unpopped items"
        );

        // 3. Cross-thread SPSC transfer.
        let (mut p, mut c) = ring_buffer::<u32, 64>();
        let total = 20_000u32;
        let handle = std::thread::spawn(move || {
            for v in 0..total {
                while p.push(v).is_err() {
                    std::thread::yield_now();
                }
            }
        });
        let mut expected = 0u32;
        while expected < total {
            if let Some(v) = c.pop() {
                assert_eq!(v, expected);
                expected += 1;
            } else {
                std::thread::yield_now();
            }
        }
        handle.join().expect("producer thread panicked");

        // 4. Zero heap allocations inside Mixer::mix_block across Hub, Bow, Gun,
        //    mid-crossfades, SFX, loops, and speech ducking.
        let mut mixer = Mixer::new();
        mixer.apply_command(AudioCommand::TriggerSfx {
            id: SoundId::Shot,
            pos: Some(Vec3::new(1.0, 0.0, -2.0)),
            gain: 1.0,
        });
        mixer.apply_command(AudioCommand::SetLoop {
            slot: 0,
            kind: LoopKind::DroneHum,
            pos: Vec3::new(0.0, 1.5, -5.0),
            vel: Vec3::new(0.0, 0.0, 10.0),
            gain: 0.8,
        });
        mixer.apply_command(AudioCommand::Speak {
            voice: CharacterVoice::Maren,
            active: true,
        });
        let mut block = [0.0f32; BLOCK_FRAMES * 2];
        let (mix_allocs, mix_deallocs) = count_allocs_and_deallocs(|| {
            for (area, mood) in [
                (AreaMusic::Hub, MusicMood::Intro),
                (AreaMusic::Bow, MusicMood::Intro),
                (AreaMusic::Bow, MusicMood::Gameplay),
                (AreaMusic::Bow, MusicMood::Victory),
                (AreaMusic::Gun, MusicMood::Intro),
                (AreaMusic::Gun, MusicMood::Gameplay),
                (AreaMusic::Gun, MusicMood::Victory),
                (AreaMusic::Hub, MusicMood::Intro),
            ] {
                mixer.apply_command(AudioCommand::SetMusic { area, mood });
                for _ in 0..200 {
                    mixer.mix_block(&mut block);
                }
            }
        });
        assert_eq!(
            mix_allocs, 0,
            "Mixer::mix_block must perform zero heap allocations across all music moods"
        );
        assert_eq!(
            mix_deallocs, 0,
            "Mixer::mix_block must perform zero heap deallocations across all music moods"
        );
    }

    #[test]
    fn audio_all_events_mapped() {
        let events = [
            vp_sim::Event::Grab { hand: 0, prop: 1 },
            vp_sim::Event::Release {
                hand: 0,
                prop: 1,
                speed: 2.0,
            },
            vp_sim::Event::Pull {
                hand: 0,
                prop: 1,
                distance: 3.0,
            },
            vp_sim::Event::Catch {
                hand: 0,
                prop: 1,
                distance: 3.0,
            },
            vp_sim::Event::Miss {
                hand: 0,
                prop: 1,
                distance: 3.0,
            },
            vp_sim::Event::Button {
                button: 0,
                on: true,
            },
            vp_sim::Event::Button {
                button: 0,
                on: false,
            },
            vp_sim::Event::Crush { prop: 1 },
            vp_sim::Event::Wear { prop: 1 },
            vp_sim::Event::Bump {
                hand: 0,
                speed: 1.5,
            },
            vp_sim::Event::Stroke {
                prop: 1,
                points: 10,
                length: 0.4,
                top_speed: 1.0,
            },
            vp_sim::Event::Erase { prop: 1 },
            vp_sim::Event::Snap { prop: 1, x: 0.0 },
            vp_sim::Event::Click { prop: 1, x: 0.5 },
            vp_sim::Event::Shot {
                hand: 1,
                gun: 2,
                hit: Some(3),
                distance: 4.0,
            },
            vp_sim::Event::DryFire { gun: 2 },
            vp_sim::Event::Empty { gun: 2 },
            vp_sim::Event::Seat { gun: 2, mag: 4 },
            vp_sim::Event::Eject { gun: 2, mag: 4 },
            vp_sim::Event::Chamber {
                gun: 2,
                chambered: true,
            },
            vp_sim::Event::Stash {
                prop: 4,
                rounds: 10,
            },
            vp_sim::Event::Unstash {
                prop: 4,
                rounds: 10,
                left: 10,
            },
            vp_sim::Event::BackpackEmpty { hand: 0 },
            vp_sim::Event::Pocket { prop: 4, hand: 0 },
            vp_sim::Event::PlatesUp,
            vp_sim::Event::Quiver { hand: 0, arrow: 5 },
            vp_sim::Event::Nock { arrow: 5, bow: 6 },
            vp_sim::Event::Loose {
                arrow: 5,
                draw: 0.5,
                speed: 40.0,
            },
            vp_sim::Event::ArrowHit {
                arrow: 5,
                hit: Some(7),
            },
            vp_sim::Event::Pop {
                balloon: 8,
                distance: 5.0,
            },
            vp_sim::Event::BalloonBack { balloon: 8 },
            vp_sim::Event::HookOut { hand: 1 },
            vp_sim::Event::Hooked {
                anchor: 0,
                distance: 6.0,
            },
            vp_sim::Event::HookRefused {
                at: Vec3::ZERO,
                distance: 3.0,
            },
            vp_sim::Event::Reeled,
            vp_sim::Event::ArrowIgnite { arrow: 5 },
            vp_sim::Event::ArrowExtinguish { arrow: 5 },
            vp_sim::Event::Ignite { prop: 7 },
            vp_sim::Event::BurnCollapse { prop: 7 },
            vp_sim::Event::BeaconLit { beacon: 0 },
            vp_sim::Event::RopeAttach {
                arrow: 5,
                target: Some(7),
            },
            vp_sim::Event::RopePull {
                rope: 0,
                length: 2.0,
            },
            vp_sim::Event::DrawbridgeDown { prop: 7 },
            vp_sim::Event::ZiplineRigged { zipline: 0 },
            vp_sim::Event::ZiplineStart {
                from: Vec3::ZERO,
                to: Vec3::Z * -10.0,
            },
            vp_sim::Event::PadlockBreak {
                padlock: 1,
                door: 2,
            },
            vp_sim::Event::Shatter { prop: 3 },
            vp_sim::Event::DroneTelegraph {
                drone: 0,
                at: Vec3::ZERO,
            },
            vp_sim::Event::DroneShot {
                drone: 0,
                at: Vec3::ZERO,
            },
            vp_sim::Event::DroneHit { drone: 0, hp: 2 },
            vp_sim::Event::DroneDestroyed {
                drone: 0,
                at: Vec3::ZERO,
            },
            vp_sim::Event::CarrierWeakPoint {
                remaining: 2,
                at: Vec3::ZERO,
            },
            vp_sim::Event::CarrierDestroyed { at: Vec3::ZERO },
            vp_sim::Event::OrbShot { at: Vec3::ZERO },
            vp_sim::Event::ShieldHit { remaining: 2 },
            vp_sim::Event::PlayerStunned,
            vp_sim::Event::MinigameStart {
                id: vp_sim::minigame::MinigameId::Bow,
            },
            vp_sim::Event::MinigameWin {
                id: vp_sim::minigame::MinigameId::Gun,
                score: 500,
            },
            vp_sim::Event::DialogueNext {
                speaker: vp_sim::minigame::CharacterId::Maren,
            },
            vp_sim::Event::Portal { target_station: 12 },
        ];

        let mut mixer = OfflineMixer::new();
        // Verify every vp_sim::Event maps and renders above -60 dBFS.
        for ev in &events {
            let id = event_to_sound(ev);
            mixer.push(AudioCommand::TriggerSfx {
                id,
                pos: None,
                gain: 1.0,
            });
            let buf = mixer.render_frames(SAMPLE_RATE as usize / 4);
            let (rms, peak) = measure_dbfs(&buf);
            assert!(
                rms > -60.0,
                "event {ev:?} -> {id:?} was too quiet: rms={rms:.2} dBFS"
            );
            assert!(
                peak <= -1.0,
                "event {ev:?} -> {id:?} exceeded peak ceiling: peak={peak:.2} dBFS"
            );
            // Let voice decay cleanly before next render.
            let _ = mixer.render_frames(SAMPLE_RATE as usize);
        }

        // Also verify every minigame SoundId in ALL_SOUNDS renders audibly and cleanly.
        for &id in ALL_SOUNDS {
            mixer.push(AudioCommand::TriggerSfx {
                id,
                pos: None,
                gain: 1.0,
            });
            let buf = mixer.render_frames(SAMPLE_RATE as usize / 4);
            let (rms, peak) = measure_dbfs(&buf);
            assert!(
                rms > -60.0,
                "SoundId::{id:?} was too quiet: rms={rms:.2} dBFS"
            );
            assert!(
                peak <= -1.0,
                "SoundId::{id:?} exceeded peak ceiling: peak={peak:.2} dBFS"
            );
            let _ = mixer.render_frames(SAMPLE_RATE as usize);
        }
    }

    #[test]
    fn audio_music_moods_levels_and_ducking() {
        let ten_secs = SAMPLE_RATE as usize * 10;
        let areas = [AreaMusic::Bow, AreaMusic::Gun];
        let moods = [MusicMood::Intro, MusicMood::Gameplay, MusicMood::Victory];

        // 1. Hub renders silence (< -90 dBFS).
        let mut m = OfflineMixer::new();
        m.push(AudioCommand::SetMusic {
            area: AreaMusic::Hub,
            mood: MusicMood::Intro,
        });
        let hub_buf = m.render_frames(SAMPLE_RATE as usize * 2);
        let (hub_rms, _) = measure_dbfs(&hub_buf);
        assert!(
            hub_rms < -90.0,
            "Hub music must be silent (< -90 dBFS), got {hub_rms:.2} dBFS"
        );

        // 2. All 6 (Bow | Gun) x (Intro | Gameplay | Victory) moods render
        //    non-silent (>= -30 dBFS) and peak <= -1.0 dBFS over 10 seconds.
        for area in areas {
            for mood in moods {
                m.push(AudioCommand::SetMusic { area, mood });
                // Advance past the 0.4 s crossfade before measuring steady-state 10 s.
                let _ = m.render_frames(SAMPLE_RATE as usize / 2);
                let buf = m.render_frames(ten_secs);
                let (rms, peak) = measure_dbfs(&buf);
                assert!(
                    rms >= -30.0,
                    "music ({area:?}, {mood:?}) too quiet: rms={rms:.2} dBFS (peak={peak:.2})"
                );
                assert!(
                    peak <= -1.0,
                    "music ({area:?}, {mood:?}) peak too hot: peak={peak:.2} dBFS (rms={rms:.2})"
                );
            }
        }

        // 3. Speech ducking lowers music RMS by 7.0..=11.0 dB (target -9 dB).
        let render_music_only = |ducked: bool| -> f32 {
            let mut ctrl = MusicController::new(SAMPLE_RATE);
            ctrl.set_music(AreaMusic::Gun, MusicMood::Gameplay);
            if ducked {
                ctrl.set_ducking(true);
            }
            let mut l = [0.0f32; BLOCK_FRAMES];
            let mut r = [0.0f32; BLOCK_FRAMES];
            // Advance past 0.4 s crossfade + duck attack so we measure steady state.
            let warmup_blocks = (SAMPLE_RATE as usize) / BLOCK_FRAMES;
            for _ in 0..warmup_blocks {
                ctrl.process_block(&mut l, &mut r);
            }
            let measure_blocks = (SAMPLE_RATE as usize * 4) / BLOCK_FRAMES;
            let mut buf = Vec::with_capacity(measure_blocks * BLOCK_FRAMES * 2);
            for _ in 0..measure_blocks {
                ctrl.process_block(&mut l, &mut r);
                for i in 0..BLOCK_FRAMES {
                    buf.push(l[i]);
                    buf.push(r[i]);
                }
            }
            measure_dbfs(&buf).0
        };

        let rms_unducked = render_music_only(false);
        let rms_ducked = render_music_only(true);
        let drop_db = rms_unducked - rms_ducked;
        assert!(
            (7.0..=11.0).contains(&drop_db),
            "speech ducking drop should be in 7.0..=11.0 dB, got {drop_db:.2} dB \
             (unducked={rms_unducked:.2}, ducked={rms_ducked:.2})"
        );

        // Verify Speak command activates both music ducking and audible voice babble.
        for voice in [CharacterVoice::Maren, CharacterVoice::Tinker7] {
            let mut m = OfflineMixer::new();
            m.push(AudioCommand::Speak {
                voice,
                active: true,
            });
            let buf = m.render_frames(SAMPLE_RATE as usize);
            let (rms, peak) = measure_dbfs(&buf);
            assert!(m.mixer().music().is_ducking());
            assert!(rms > -45.0, "voice {voice:?} too quiet: {rms:.2} dBFS");
            assert!(peak <= -1.0, "voice {voice:?} peak too hot: {peak:.2} dBFS");
        }
    }

    fn channel_rms(stereo_interleaved: &[f32]) -> (f32, f32) {
        let mut sum_l = 0.0f64;
        let mut sum_r = 0.0f64;
        let frames = stereo_interleaved.len() / 2;
        for i in 0..frames {
            let l = stereo_interleaved[i * 2] as f64;
            let r = stereo_interleaved[i * 2 + 1] as f64;
            sum_l += l * l;
            sum_r += r * r;
        }
        (
            (sum_l / frames as f64).sqrt() as f32,
            (sum_r / frames as f64).sqrt() as f32,
        )
    }

    /// Estimates fundamental frequency of a mono waveform via DFT search in `100..260 Hz`.
    fn estimate_drone_hz(stereo_interleaved: &[f32], sr: f32) -> f32 {
        // Skip initial 50 ms slew transient and sum to mono.
        let skip_frames = (sr * 0.05) as usize;
        let frames = stereo_interleaved.len() / 2;
        let mut best_hz = 0.0f32;
        let mut best_mag = -1.0f64;
        for hz_tenth in 1200..=2200 {
            let hz = hz_tenth as f32 * 0.1;
            let w = std::f64::consts::TAU * hz as f64 / sr as f64;
            let mut re = 0.0f64;
            let mut im = 0.0f64;
            for f in skip_frames..frames {
                let s = 0.5 * (stereo_interleaved[f * 2] + stereo_interleaved[f * 2 + 1]) as f64;
                let angle = w * f as f64;
                re += s * angle.cos();
                im -= s * angle.sin();
            }
            let mag = re * re + im * im;
            if mag > best_mag {
                best_mag = mag;
                best_hz = hz;
            }
        }
        best_hz
    }

    #[test]
    fn audio_positional_pan_and_doppler() {
        // 1. Stereo panning: left (-X) vs right (+X) relative to default listener facing -Z.
        let mut m_left = OfflineMixer::new();
        m_left.push(AudioCommand::SetListener(vp_sim::Pose::IDENTITY));
        m_left.push(AudioCommand::TriggerSfx {
            id: SoundId::BeaconLit,
            pos: Some(Vec3::new(-3.0, 0.0, 0.0)),
            gain: 1.0,
        });
        let buf_left = m_left.render_frames(SAMPLE_RATE as usize / 2);
        let (ll, lr) = channel_rms(&buf_left);
        assert!(
            ll > lr * 3.0,
            "left-positioned sound must be much louder in left channel: L={ll:.4}, R={lr:.4}"
        );

        let mut m_right = OfflineMixer::new();
        m_right.push(AudioCommand::SetListener(vp_sim::Pose::IDENTITY));
        m_right.push(AudioCommand::TriggerSfx {
            id: SoundId::BeaconLit,
            pos: Some(Vec3::new(3.0, 0.0, 0.0)),
            gain: 1.0,
        });
        let buf_right = m_right.render_frames(SAMPLE_RATE as usize / 2);
        let (rl, rr) = channel_rms(&buf_right);
        assert!(
            rr > rl * 3.0,
            "right-positioned sound must be much louder in right channel: L={rl:.4}, R={rr:.4}"
        );

        // Distance attenuation: near (1 m) louder than far (10 m).
        let mut m_near = OfflineMixer::new();
        m_near.push(AudioCommand::TriggerSfx {
            id: SoundId::Loose,
            pos: Some(Vec3::new(0.0, 0.0, -1.0)),
            gain: 1.0,
        });
        let near_rms = measure_dbfs(&m_near.render_frames(SAMPLE_RATE as usize / 3)).0;

        let mut m_far = OfflineMixer::new();
        m_far.push(AudioCommand::TriggerSfx {
            id: SoundId::Loose,
            pos: Some(Vec3::new(0.0, 0.0, -10.0)),
            gain: 1.0,
        });
        let far_rms = measure_dbfs(&m_far.render_frames(SAMPLE_RATE as usize / 3)).0;
        assert!(
            near_rms > far_rms + 6.0,
            "distance attenuation failed: near={near_rms:.2} dBFS, far={far_rms:.2} dBFS"
        );

        // 2. DroneHum radial Doppler frequency shift: approaching > stationary > receding.
        let render_drone = |vel_z: f32| -> f32 {
            let mut m = OfflineMixer::new();
            m.push(AudioCommand::SetListener(vp_sim::Pose::IDENTITY));
            m.push(AudioCommand::SetLoop {
                slot: 0,
                kind: LoopKind::DroneHum,
                pos: Vec3::new(0.0, 0.0, -10.0),
                vel: Vec3::new(0.0, 0.0, vel_z),
                gain: 1.0,
            });
            let buf = m.render_frames(SAMPLE_RATE as usize / 2);
            estimate_drone_hz(&buf, SAMPLE_RATE as f32)
        };

        let hz_approaching = render_drone(30.0); // moving +Z toward origin
        let hz_stationary = render_drone(0.0);
        let hz_receding = render_drone(-30.0); // moving -Z away from origin

        assert!(
            hz_approaching > hz_stationary + 8.0 && hz_stationary > hz_receding + 8.0,
            "expected Doppler shift approaching > stationary > receding, got \
             approaching={hz_approaching:.1} Hz, stationary={hz_stationary:.1} Hz, receding={hz_receding:.1} Hz"
        );
    }

    #[test]
    fn audio_write_wav_header_and_engine_fallback() {
        let mut m = OfflineMixer::new();
        m.push(AudioCommand::TriggerSfx {
            id: SoundId::MinigameWin,
            pos: None,
            gain: 1.0,
        });
        let frames = 1024usize;
        let samples = m.render_frames(frames);
        let path = std::env::temp_dir().join(format!("vp_audio_test_{}.wav", std::process::id()));
        write_wav(&path, SAMPLE_RATE, &samples).expect("write_wav should succeed");
        let bytes = std::fs::read(&path).expect("wav file should exist");
        let _ = std::fs::remove_file(&path);
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        assert_eq!(&bytes[36..40], b"data");
        assert_eq!(bytes.len(), 44 + frames * 4);

        // AudioEngine::new() must succeed without error or panic (live or null-sink fallback).
        let mut engine = AudioEngine::new();
        let _ = engine.push(AudioCommand::SetMusic {
            area: AreaMusic::Hub,
            mood: MusicMood::Intro,
        });
    }

    #[test]
    fn s1_audio_engine_new_fast_and_sfx_while_pending() {
        use std::time::{Duration, Instant};

        // 1. AudioEngine::new() must return in <= 50 ms without blocking on music render.
        let t0 = Instant::now();
        let mut engine = AudioEngine::new();
        let startup_elapsed = t0.elapsed();
        assert!(
            startup_elapsed.as_millis() <= 50,
            "AudioEngine::new() took {:?} (> 50 ms budget; is_live={})",
            startup_elapsed,
            engine.is_live()
        );

        // Lock-free priority update via push/send.
        let _ = engine.push(AudioCommand::SetMusic {
            area: AreaMusic::Gun,
            mood: MusicMood::Gameplay,
        });
        assert_eq!(
            engine.track_bank().priority_slot(),
            music_ctrl::slot_index(AreaMusic::Gun, MusicMood::Gameplay)
        );
        let _ = engine.send(AudioCommand::TriggerSfx {
            id: SoundId::Shot,
            pos: None,
            gain: 1.0,
        });

        // Drop must cancel any background render promptly (never waiting 16 s).
        let t_drop = Instant::now();
        drop(engine);
        let drop_elapsed = t_drop.elapsed();
        assert!(
            drop_elapsed < Duration::from_millis(500),
            "AudioEngine::drop() took {:?} (expected prompt cancellation < 500 ms)",
            drop_elapsed
        );

        // 2. Mixer::with_track_bank plays SFX immediately while music slots are pending (null),
        //    and smoothly fades in music over 1.0 s once a slot is published.
        let bank = Arc::new(TrackBank::new());
        let mut mixer = Mixer::with_track_bank(SAMPLE_RATE, Arc::clone(&bank));
        mixer.apply_command(AudioCommand::SetMusic {
            area: AreaMusic::Bow,
            mood: MusicMood::Intro,
        });

        // While slot 0 is null, music outputs silence.
        let mut pending_buf = vec![0.0f32; (SAMPLE_RATE as usize / 5) * 2];
        mixer.mix_block(&mut pending_buf);
        let (pending_rms, _) = measure_dbfs(&pending_buf);
        assert!(
            pending_rms < -90.0,
            "pending music slot must output silence (< -90 dBFS), got {pending_rms:.2} dBFS"
        );

        // SFX still works immediately while music slots are pending.
        mixer.apply_command(AudioCommand::TriggerSfx {
            id: SoundId::Shot,
            pos: None,
            gain: 1.0,
        });
        let mut sfx_buf = vec![0.0f32; (SAMPLE_RATE as usize / 4) * 2];
        mixer.mix_block(&mut sfx_buf);
        let (sfx_rms, sfx_peak) = measure_dbfs(&sfx_buf);
        assert!(
            sfx_rms > -50.0,
            "SFX must play audibly while music is pending: rms={sfx_rms:.2} dBFS"
        );
        assert!(
            sfx_peak <= -1.0,
            "SFX peak must stay <= -1.0 dBFS, got {sfx_peak:.2} dBFS"
        );

        // Let the one-shot SFX finish completely so only arriving music is measured next.
        let mut decay_buf = vec![0.0f32; SAMPLE_RATE as usize * 2];
        mixer.mix_block(&mut decay_buf);

        // Publish slot 0 into the TrackBank and verify smooth 1.0 s arrival fade-in.
        let track0 = music_ctrl::render_slot(0, SAMPLE_RATE, None)
            .expect("unstopped render_slot(0) must succeed");
        assert!(bank.publish(0, track0));

        // Capture 1.5 s across arrival: [0.0..0.2 s] (early fade-in) vs [1.0..1.5 s] (steady state).
        let mut arrival_buf = vec![0.0f32; (SAMPLE_RATE as usize * 3 / 2) * 2];
        mixer.mix_block(&mut arrival_buf);
        let first_sample_abs = arrival_buf[0].abs().max(arrival_buf[1].abs());
        assert!(
            first_sample_abs < 0.01,
            "arrival fade-in must start click-free near zero, first sample abs={first_sample_abs:.5}"
        );
        let early_end = (SAMPLE_RATE as usize / 5) * 2;
        let steady_start = SAMPLE_RATE as usize * 2;
        let (early_rms, _) = measure_dbfs(&arrival_buf[..early_end]);
        let (steady_rms, steady_peak) = measure_dbfs(&arrival_buf[steady_start..]);
        assert!(
            steady_rms >= -30.0,
            "arrived music steady-state must be >= -30 dBFS, got {steady_rms:.2} dBFS"
        );
        assert!(
            steady_peak <= -1.0,
            "arrived music peak must stay <= -1.0 dBFS, got {steady_peak:.2} dBFS"
        );
        assert!(
            steady_rms > early_rms + 6.0,
            "1.0 s arrival fade-in expected steady RMS > early RMS + 6 dB, got early={early_rms:.2}, steady={steady_rms:.2}"
        );

        // 3. Background worker prioritizes `bank.priority` first and cancels promptly on stop.
        #[cfg(not(target_arch = "wasm32"))]
        {
            let worker_bank = Arc::new(TrackBank::new());
            worker_bank.set_priority(AreaMusic::Gun, MusicMood::Gameplay);
            let prio_idx = music_ctrl::slot_index(AreaMusic::Gun, MusicMood::Gameplay)
                .expect("Gun/Gameplay has a slot");
            let worker = output::spawn_render_worker(Arc::clone(&worker_bank), SAMPLE_RATE)
                .expect("render worker thread should spawn");

            let deadline = Instant::now() + Duration::from_secs(10);
            while worker_bank.ready_count() == 0 && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(
                worker_bank.is_slot_ready(prio_idx),
                "prioritized slot {prio_idx} (Gun/Gameplay) must render first (ready_count={})",
                worker_bank.ready_count()
            );

            // Request stop immediately so the remaining 5 tracks cancel promptly.
            let t_cancel = Instant::now();
            worker_bank.request_stop();
            worker.join().expect("render worker must not panic");
            let cancel_elapsed = t_cancel.elapsed();
            assert!(
                cancel_elapsed < Duration::from_millis(500),
                "background render worker cancellation took {:?} (expected < 500 ms)",
                cancel_elapsed
            );
        }
    }

    #[test]
    fn s2_audio_callback_zero_alloc_and_zero_dealloc_across_track_arrival() {
        // Pre-render and box all 6 tracks BEFORE enabling allocation/deallocation tracking
        // so publishing them mid-loop exercises the real `null -> populated` transition
        // without allocating inside the measured closure.
        let mut boxed_tracks: [Option<Box<TrackBuf>>; 6] = std::array::from_fn(|slot| {
            let buf = music_ctrl::render_slot(slot, SAMPLE_RATE, None)
                .expect("unstopped render_slot must succeed");
            Some(Box::new(buf))
        });

        let bank = Arc::new(TrackBank::new());
        let mut mixer = Mixer::with_track_bank(SAMPLE_RATE, Arc::clone(&bank));
        let mut block = [0.0f32; BLOCK_FRAMES * 2];
        let mut last_energy = 0.0f32;

        let (allocs, deallocs) = count_allocs_and_deallocs(|| {
            // Start in Bow/Intro while all slots are still null + active SFX, loop, and speech.
            mixer.apply_command(AudioCommand::SetMusic {
                area: AreaMusic::Bow,
                mood: MusicMood::Intro,
            });
            mixer.apply_command(AudioCommand::TriggerSfx {
                id: SoundId::Loose,
                pos: Some(Vec3::new(-1.5, 0.0, -2.0)),
                gain: 0.9,
            });
            mixer.apply_command(AudioCommand::SetLoop {
                slot: 0,
                kind: LoopKind::DroneHum,
                pos: Vec3::new(0.0, 1.0, -4.0),
                vel: Vec3::new(0.0, 0.0, 8.0),
                gain: 0.7,
            });
            mixer.apply_command(AudioCommand::Speak {
                voice: CharacterVoice::Maren,
                active: true,
            });
            for _ in 0..50 {
                mixer.mix_block(&mut block);
            }

            // Slot 0 arrives mid-loop (null -> populated) while Bow/Intro is active.
            if let Some(b0) = boxed_tracks[0].take() {
                assert!(bank.publish_boxed(0, b0));
            }
            for _ in 0..200 {
                mixer.mix_block(&mut block);
            }

            // Switch to Gun/Gameplay while slot 4 is still null, then publish slot 4 mid-loop.
            mixer.apply_command(AudioCommand::Speak {
                voice: CharacterVoice::Maren,
                active: false,
            });
            mixer.apply_command(AudioCommand::SetMusic {
                area: AreaMusic::Gun,
                mood: MusicMood::Gameplay,
            });
            for _ in 0..50 {
                mixer.mix_block(&mut block);
            }
            if let Some(b4) = boxed_tracks[4].take() {
                assert!(bank.publish_boxed(4, b4));
            }
            for _ in 0..400 {
                mixer.mix_block(&mut block);
            }

            // Publish remaining slots mid-loop and switch across Hub / Bow / Gun moods.
            for slot in [1usize, 2, 3, 5] {
                if let Some(b) = boxed_tracks[slot].take() {
                    assert!(bank.publish_boxed(slot, b));
                }
            }
            for (area, mood) in [
                (AreaMusic::Hub, MusicMood::Intro),
                (AreaMusic::Bow, MusicMood::Gameplay),
                (AreaMusic::Bow, MusicMood::Victory),
                (AreaMusic::Gun, MusicMood::Intro),
                (AreaMusic::Gun, MusicMood::Victory),
                (AreaMusic::Hub, MusicMood::Intro),
                (AreaMusic::Gun, MusicMood::Gameplay),
            ] {
                mixer.apply_command(AudioCommand::SetMusic { area, mood });
                for _ in 0..160 {
                    mixer.mix_block(&mut block);
                }
            }
            for &s in &block {
                last_energy += s * s;
            }
        });

        assert_eq!(
            allocs, 0,
            "audio callback path must perform zero heap allocations across track arrival"
        );
        assert_eq!(
            deallocs, 0,
            "audio callback path must perform zero heap deallocations across track arrival"
        );
        assert!(
            last_energy > 1e-6,
            "expected non-silent music output after tracks arrived"
        );
    }

    fn tone_clip(secs: f32) -> Box<Clip> {
        let n = (24_000.0 * secs) as usize;
        Box::new(Clip {
            rate: 24_000,
            samples: (0..n)
                .map(|k| ((k as f32 * 0.115).sin() * 12_000.0) as i16)
                .collect(),
        })
    }

    fn rms(x: impl Iterator<Item = f32>) -> f32 {
        let (mut sum, mut n) = (0.0f32, 0usize);
        for v in x {
            sum += v * v;
            n += 1;
        }
        (sum / n.max(1) as f32).sqrt()
    }

    #[test]
    fn a_recorded_line_plays_from_its_speaker_then_ends() {
        let clips = Arc::new(ClipBank::new(4));
        assert!(clips.publish(2, tone_clip(0.5)));
        let mut mixer = Mixer::with_track_bank(SAMPLE_RATE, Arc::new(TrackBank::new()))
            .with_clips(Arc::clone(&clips));
        mixer.apply_command(AudioCommand::SetListener(vp_sim::Pose::IDENTITY));
        // Off to the right, 3 m.
        mixer.apply_command(AudioCommand::SayLine {
            line: 2,
            pos: Vec3::new(3.0, 0.0, 0.0),
        });
        assert!(mixer.line_playing());
        assert!(mixer.music().is_ducking(), "music ducks under the line");
        let mut out = vec![0.0f32; 4800 * 2];
        mixer.mix_block(&mut out);
        let l = rms(out.iter().step_by(2).copied());
        let r = rms(out.iter().skip(1).step_by(2).copied());
        assert!(r > 0.05, "audible: {r}");
        assert!(r > 2.0 * l, "from the right: L {l} R {r}");
        // 0.5 s in all: over after another 0.5 s.
        let mut rest = vec![0.0f32; 24_000 * 2];
        mixer.mix_block(&mut rest);
        assert!(!mixer.line_playing());
        assert!(!mixer.music().is_ducking(), "music comes back");
        let tail = rms(rest[rest.len() - 2000..].iter().copied());
        assert!(tail < 1e-4, "silent after: {tail}");
    }

    #[test]
    fn a_line_without_a_clip_plays_nothing() {
        let clips = Arc::new(ClipBank::new(4));
        let mut mixer =
            Mixer::with_track_bank(SAMPLE_RATE, Arc::new(TrackBank::new())).with_clips(clips);
        mixer.apply_command(AudioCommand::SayLine {
            line: 1,
            pos: Vec3::ZERO,
        });
        assert!(!mixer.line_playing());
        let mut out = vec![0.0f32; 2400 * 2];
        mixer.mix_block(&mut out);
        assert!(rms(out.iter().copied()) < 1e-6);
        // Out of range too.
        mixer.apply_command(AudioCommand::SayLine {
            line: 999,
            pos: Vec3::ZERO,
        });
        assert!(!mixer.line_playing());
    }

    #[test]
    fn stopping_a_line_fades_it_out() {
        let clips = Arc::new(ClipBank::new(1));
        assert!(clips.publish(0, tone_clip(2.0)));
        let mut mixer =
            Mixer::with_track_bank(SAMPLE_RATE, Arc::new(TrackBank::new())).with_clips(clips);
        mixer.apply_command(AudioCommand::SayLine {
            line: 0,
            pos: Vec3::new(0.0, 0.0, -1.0),
        });
        let mut out = vec![0.0f32; 960 * 2];
        mixer.mix_block(&mut out);
        mixer.apply_command(AudioCommand::StopLine);
        assert!(!mixer.music().is_ducking());
        let mut fade = vec![0.0f32; 1440 * 2];
        mixer.mix_block(&mut fade);
        assert!(!mixer.line_playing(), "gone within 30 ms");
    }

    #[test]
    fn recorded_lines_never_allocate_or_free_on_the_audio_thread() {
        let clips = Arc::new(ClipBank::new(3));
        let mut pending = [
            Some(tone_clip(0.3)),
            Some(tone_clip(0.2)),
            Some(tone_clip(0.4)),
        ];
        let mut mixer = Mixer::with_track_bank(SAMPLE_RATE, Arc::new(TrackBank::new()))
            .with_clips(Arc::clone(&clips));
        let mut block = [0.0f32; BLOCK_FRAMES * 2];
        let mut energy = 0.0f32;
        let (allocs, deallocs) = count_allocs_and_deallocs(|| {
            // Asked before its clip arrives: nothing (the client babbles).
            mixer.apply_command(AudioCommand::SayLine {
                line: 0,
                pos: Vec3::new(1.0, 1.6, -2.0),
            });
            for _ in 0..20 {
                mixer.mix_block(&mut block);
            }
            for (k, clip) in pending.iter_mut().enumerate() {
                // Each clip arrives mid-run, then plays, and one is cut off.
                assert!(clips.publish(k, clip.take().unwrap()));
                mixer.apply_command(AudioCommand::SayLine {
                    line: k as u16,
                    pos: Vec3::new(-2.0, 1.6, -1.0),
                });
                for _ in 0..60 {
                    mixer.mix_block(&mut block);
                    energy += block.iter().map(|s| s * s).sum::<f32>();
                }
                if k == 2 {
                    mixer.apply_command(AudioCommand::StopLine);
                }
                for _ in 0..80 {
                    mixer.mix_block(&mut block);
                }
            }
        });
        assert_eq!(allocs, 0, "no allocation playing recorded lines");
        assert_eq!(deallocs, 0, "no clip freed on the audio thread");
        assert!(energy > 1e-3);
        assert_eq!(clips.ready(), 3);
    }

    #[test]
    fn holodeck_loops_render_audibly_with_zero_allocs() {
        let mut mixer = Mixer::with_track_bank(SAMPLE_RATE, Arc::new(TrackBank::new()));
        let mut block = [0.0f32; BLOCK_FRAMES * 2];
        let kinds = [
            LoopKind::JungleRiver,
            LoopKind::Rain,
            LoopKind::ThresholdHum,
            LoopKind::WaterPour,
            LoopKind::ShuttleCabin,
            LoopKind::CrowdMurmur,
        ];
        let mut levels = [0.0f32; 6];
        let (allocs, deallocs) = count_allocs_and_deallocs(|| {
            for (idx, &kind) in kinds.iter().enumerate() {
                mixer.apply_command(AudioCommand::SetLoop {
                    slot: 0,
                    kind,
                    pos: Vec3::new(0.0, 0.0, -2.0),
                    vel: Vec3::ZERO,
                    gain: 1.0,
                });
                let mut sum_sq = 0.0f32;
                let mut count = 0usize;
                for _ in 0..40 {
                    mixer.mix_block(&mut block);
                    for &s in &block {
                        sum_sq += s * s;
                        count += 1;
                    }
                }
                levels[idx] = (sum_sq / count as f32).sqrt();
            }
        });
        assert_eq!(allocs, 0, "new loops must not allocate");
        assert_eq!(deallocs, 0, "new loops must not deallocate");
        for (idx, kind) in kinds.iter().enumerate() {
            assert!(
                levels[idx] > 1e-3,
                "loop {kind:?} too quiet: rms={}",
                levels[idx]
            );
        }
    }
}
