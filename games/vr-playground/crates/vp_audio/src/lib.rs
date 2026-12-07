//! Audio engine for the VR Interaction Playground: lock-free SPSC ring buffer,
//! procedural SFX / ambient loops / character voices, procedural music wrapper
//! over `crates/music`, offline WAV renderer, and `cpal` output stream.

pub mod mixer;
pub mod music_ctrl;
pub mod output;
pub mod ring;
pub mod sfx;

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

pub use mixer::{
    AudioCommand, BLOCK_FRAMES, MAX_LOOP_SLOTS, MAX_SFX_VOICES, Mixer, OfflineMixer, SAMPLE_RATE,
};
pub use music_ctrl::{AreaMusic, MusicController, MusicMood};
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

    // SAFETY: Delegates directly to the system allocator and increments a
    // lock-free atomic counter only when tracking is enabled (never calls TLS
    // or re-enters the allocator).
    unsafe impl GlobalAlloc for CountingAlloc {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            if TRACK_ALLOCS.load(Ordering::Relaxed) {
                ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
            }
            unsafe { System.alloc(layout) }
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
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

    fn count_allocs<F: FnOnce()>(f: F) -> usize {
        ALLOC_COUNT.store(0, Ordering::SeqCst);
        TRACK_ALLOCS.store(true, Ordering::SeqCst);
        f();
        TRACK_ALLOCS.store(false, Ordering::SeqCst);
        ALLOC_COUNT.load(Ordering::SeqCst)
    }

    #[test]
    fn audio_ring_lock_free_and_zero_alloc() {
        // 1. Exact capacity, FIFO ordering, wraparound, and zero heap allocations on push/pop.
        let (mut prod, mut cons) = ring_buffer::<u32, 16>();
        let allocs = count_allocs(|| {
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
        let mix_allocs = count_allocs(|| {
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
}
