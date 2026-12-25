//! The sound of the ride, made as it is heard: the wind (louder and
//! brighter with speed), the board's edge on the snow, the thump of a
//! landing, the countdown's beeps and the chimes of a trick or a split;
//! under them the radio, Ten-Eighty FM, the flat game's own station played
//! by the same music engine. No recordings: the announcers are not in the
//! headset yet.
//!
//! The mixer is plain arithmetic and is tested without a sound card. The
//! music is made on a thread of its own and handed over through a queue,
//! so a slow headset drops music, never the ride's own sounds.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use crate::play::Cue;

/// The flat game's station table.
const STATIONS: &str = include_str!("../../sb_game/stations.json");

/// What the ride sounds like this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ride {
    /// m/s.
    pub speed: f32,
    /// The edge on the snow, 0 .. 1 (spray and skid).
    pub edge: f32,
    pub airborne: bool,
    /// The run is on: the radio plays up; at the gate it plays down.
    pub riding: bool,
}

/// A number the game sets and the sound thread reads.
struct Level(AtomicU32);

impl Level {
    fn new(v: f32) -> Level {
        Level(AtomicU32::new(v.to_bits()))
    }
    fn set(&self, v: f32) {
        self.0.store(v.to_bits(), Ordering::Relaxed);
    }
    fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
}

struct Shared {
    speed: Level,
    edge: Level,
    air: AtomicBool,
    riding: AtomicBool,
    sound: Level,
    music: Level,
    quit: AtomicBool,
    /// The radio, made ahead: left and right, sample by sample.
    radio: Mutex<VecDeque<[f32; 2]>>,
}

/// One short sound, part-way through.
#[derive(Clone, Copy)]
struct Voice {
    kind: Kind,
    /// Seconds in, and how loud.
    t: f32,
    gain: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Tick,
    Beep(f32),
    Whoosh,
    Thump,
    Crash,
    Chime(f32, f32),
}

impl Voice {
    fn length(&self) -> f32 {
        match self.kind {
            Kind::Tick => 0.03,
            Kind::Beep(f) if f > 900.0 => 0.5,
            Kind::Beep(_) => 0.14,
            Kind::Whoosh => 0.25,
            Kind::Thump => 0.3,
            Kind::Crash => 0.7,
            Kind::Chime(..) => 0.6,
        }
    }

    fn sample(&self, noise: f32) -> f32 {
        let t = self.t;
        let k = (1.0 - t / self.length()).max(0.0);
        let tone = |f: f32| (std::f32::consts::TAU * f * t).sin();
        let on = (t * 400.0).min(1.0);
        self.gain
            * on
            * match self.kind {
                Kind::Tick => 0.25 * k * tone(1400.0),
                Kind::Beep(f) => 0.22 * k.sqrt() * (tone(f) + 0.3 * tone(2.0 * f)),
                Kind::Whoosh => 0.2 * (k * (1.0 - k) * 4.0) * noise,
                Kind::Thump => k * k * (0.7 * tone(48.0 + 60.0 * k) + 0.25 * noise * k),
                Kind::Crash => k * k * (0.5 * noise + 0.5 * tone(40.0 + 50.0 * k)),
                Kind::Chime(a, b) => {
                    let second = ((t - 0.12) * 400.0).clamp(0.0, 1.0);
                    0.16 * k * (tone(a) * (1.0 - second) + tone(b) * second + 0.2 * tone(2.0 * b))
                }
            }
    }
}

/// The ride's sounds, one sample at a time. No device, no clock.
pub struct Mixer {
    rate: f32,
    seed: u32,
    voices: Vec<Voice>,
    /// The wind and the edge: noise through a filter each, eased to where
    /// the ride puts them.
    wind: [f32; 2],
    wind_gain: f32,
    wind_tone: f32,
    edge: [f32; 2],
    edge_gain: f32,
}

impl Mixer {
    pub fn new(rate: u32) -> Mixer {
        Mixer {
            rate: rate as f32,
            seed: 0x1080,
            voices: Vec::with_capacity(16),
            wind: [0.0; 2],
            wind_gain: 0.0,
            wind_tone: 0.05,
            edge: [0.0; 2],
            edge_gain: 0.0,
        }
    }

    fn noise(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    pub fn cue(&mut self, cue: Cue) {
        let (kind, gain) = match cue {
            Cue::Tick => (Kind::Tick, 1.0),
            Cue::Count => (Kind::Beep(660.0), 1.0),
            Cue::Go => (Kind::Beep(990.0), 1.0),
            Cue::Jump => (Kind::Whoosh, 1.0),
            Cue::Land(impact) => (Kind::Thump, (impact / 10.0).clamp(0.25, 1.0)),
            Cue::Trick(points) => (
                Kind::Chime(880.0, 1320.0),
                0.6 + 0.4 * (points as f32 / 2000.0).min(1.0),
            ),
            Cue::Crash => (Kind::Crash, 1.0),
            Cue::Checkpoint => (Kind::Chime(1320.0, 1320.0), 0.7),
            Cue::Finish => (Kind::Chime(990.0, 1485.0), 1.0),
        };
        if self.voices.len() < self.voices.capacity() {
            self.voices.push(Voice { kind, t: 0.0, gain });
        }
    }

    /// The next sample, left and right, of the ride as `ride` has it.
    pub fn sample(&mut self, ride: &Ride) -> [f32; 2] {
        let dt = 1.0 / self.rate;
        // The wind: nothing at rest, a roar at 100 km/h, and brighter the
        // faster; the edge: a hiss while the board is on the snow.
        let v = (ride.speed / 28.0).clamp(0.0, 1.4);
        let ease = (dt * 6.0).min(1.0);
        self.wind_gain += (0.42 * v * v - self.wind_gain) * ease;
        self.wind_tone += ((0.02 + 0.1 * v) - self.wind_tone) * ease;
        let edge = if ride.airborne {
            0.0
        } else {
            (0.05 * v + 0.3 * ride.edge).min(0.4)
        };
        self.edge_gain += (edge - self.edge_gain) * (dt * 20.0).min(1.0);

        let mut out = [0.0f32; 2];
        for (o, wind) in out.iter_mut().zip(0..2) {
            let n = self.noise();
            // A low-pass, its corner rising with speed.
            self.wind[wind] += (n - self.wind[wind]) * self.wind_tone;
            *o += self.wind_gain * self.wind[wind] * 2.2;
        }
        // A high-pass: what a low-pass leaves behind.
        let n = self.noise();
        self.edge[0] += (n - self.edge[0]) * 0.35;
        self.edge[1] += (self.edge[0] - self.edge[1]) * 0.6;
        let hiss = (n - self.edge[1]) * self.edge_gain;
        let n = self.noise();
        let mut voices = 0.0;
        for voice in &mut self.voices {
            voices += voice.sample(n);
            voice.t += dt;
        }
        self.voices.retain(|v| v.t < v.length());
        for o in &mut out {
            *o += hiss + voices;
        }
        out
    }
}

/// The sound, playing. Dropping it stops it.
pub struct Sound {
    shared: Arc<Shared>,
    cues: Sender<Cue>,
    _stream: Option<cpal::Stream>,
    radio: Option<std::thread::JoinHandle<()>>,
    /// The output's rate, or why there is none.
    pub status: String,
}

impl Sound {
    /// Opens the system's output (AAudio on the headset) and starts the
    /// radio. With no output, a `Sound` that takes everything and plays
    /// nothing. `sound` and `music` are the levels, 0 .. 1.
    pub fn new(sound: f32, music: f32) -> Sound {
        let shared = Arc::new(Shared {
            speed: Level::new(0.0),
            edge: Level::new(0.0),
            air: AtomicBool::new(false),
            riding: AtomicBool::new(false),
            sound: Level::new(sound),
            music: Level::new(music),
            quit: AtomicBool::new(false),
            radio: Mutex::new(VecDeque::new()),
        });
        let (cues, taken) = channel();
        let (stream, status) = match open(Arc::clone(&shared), taken) {
            Ok((stream, rate)) => (Some((stream, rate)), format!("{rate} Hz")),
            Err(e) => (None, format!("no sound: {e}")),
        };
        let radio = match &stream {
            Some((_, rate)) if music > 0.0 => {
                let (shared, rate) = (Arc::clone(&shared), *rate);
                std::thread::Builder::new()
                    .name("radio".into())
                    .spawn(move || radio(&shared, rate))
                    .ok()
            }
            _ => None,
        };
        Sound {
            shared,
            cues,
            _stream: stream.map(|s| s.0),
            radio,
            status,
        }
    }

    pub fn ride(&self, r: &Ride) {
        self.shared.speed.set(r.speed);
        self.shared.edge.set(r.edge);
        self.shared.air.store(r.airborne, Ordering::Relaxed);
        self.shared.riding.store(r.riding, Ordering::Relaxed);
    }

    pub fn cue(&self, cue: Cue) {
        let _ = self.cues.send(cue);
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        self.shared.quit.store(true, Ordering::Relaxed);
        self._stream = None;
        if let Some(t) = self.radio.take() {
            let _ = t.join();
        }
    }
}

/// How much of the radio is kept made ahead (seconds).
const AHEAD: f32 = 0.4;

/// Makes the radio, a little ahead of where it is heard.
fn radio(shared: &Shared, rate: u32) {
    use music::player::Player;
    use music::radio::{EPOCH, Station, wall_parts};
    let Ok(stations) = Station::parse_list(STATIONS) else {
        return;
    };
    let mut player = Player::new(1080, f64::from(rate), stations);
    // The station is on air whether or not anyone listens: tuned in at the
    // time it is now.
    let wall = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(EPOCH, |d| d.as_secs_f64());
    let (day, sec) = wall_parts(wall);
    let (mut l, mut r) = ([0.0f32; 128], [0.0f32; 128]);
    let full = (AHEAD * rate as f32) as usize;
    while !shared.quit.load(Ordering::Relaxed) {
        let have = shared.radio.lock().map_or(full, |q| q.len());
        if have >= full {
            std::thread::sleep(std::time::Duration::from_millis(8));
            continue;
        }
        let energy = if shared.riding.load(Ordering::Relaxed) {
            1.0
        } else {
            0.55
        };
        player.set_params(0.0, day as f32, sec as f32, 1.0, energy);
        player.process(&mut l, &mut r);
        if let Ok(mut q) = shared.radio.lock() {
            q.extend(l.iter().zip(&r).map(|(a, b)| [*a, *b]));
        }
    }
}

fn open(shared: Arc<Shared>, cues: Receiver<Cue>) -> Result<(cpal::Stream, u32), String> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{BufferSize, SampleFormat, StreamConfig};
    let device = cpal::default_host()
        .default_output_device()
        .ok_or("no output device")?;
    let default = device.default_output_config().map_err(|e| e.to_string())?;
    if default.sample_format() != SampleFormat::F32 {
        return Err(format!(
            "the output takes {:?}, not f32",
            default.sample_format()
        ));
    }
    let config = StreamConfig {
        channels: default.channels(),
        sample_rate: default.sample_rate(),
        buffer_size: BufferSize::Default,
    };
    let rate = config.sample_rate;
    let channels = usize::from(config.channels.max(1));
    let mut mixer = Mixer::new(rate);
    let mut music = 0.0f32;
    let stream = device
        .build_output_stream(
            config,
            move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
                while let Ok(cue) = cues.try_recv() {
                    mixer.cue(cue);
                }
                let ride = Ride {
                    speed: shared.speed.get(),
                    edge: shared.edge.get(),
                    airborne: shared.air.load(Ordering::Relaxed),
                    riding: shared.riding.load(Ordering::Relaxed),
                };
                let (sound, level) = (shared.sound.get(), shared.music.get());
                // The radio's queue, if the thread making it is not at it
                // this instant; else this block goes without.
                let mut queue = shared.radio.try_lock().ok();
                for frame in out.chunks_mut(channels) {
                    let [mut l, mut r] = mixer.sample(&ride).map(|x| x * sound);
                    if let Some([a, b]) = queue.as_mut().and_then(|q| q.pop_front()) {
                        // Eased in, so the radio never starts with a click.
                        music += (level - music) * 0.0005;
                        l += a * music;
                        r += b * music;
                    } else {
                        music = 0.0;
                    }
                    let both = [l.clamp(-1.0, 1.0), r.clamp(-1.0, 1.0)];
                    for (i, s) in frame.iter_mut().enumerate() {
                        *s = if channels == 1 {
                            0.5 * (both[0] + both[1])
                        } else {
                            both.get(i).copied().unwrap_or(0.0)
                        };
                    }
                }
            },
            |_| {},
            None,
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok((stream, rate))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms(m: &mut Mixer, ride: &Ride, secs: f32) -> f32 {
        let n = (secs * 48000.0) as usize;
        let sum: f32 = (0..n)
            .map(|_| {
                let [l, r] = m.sample(ride);
                assert!(l.is_finite() && r.is_finite() && l.abs() < 4.0);
                l * l + r * r
            })
            .sum();
        (sum / (2 * n) as f32).sqrt()
    }

    #[test]
    fn at_rest_it_is_silent_and_the_wind_rises_with_speed() {
        let mut m = Mixer::new(48000);
        assert!(rms(&mut m, &Ride::default(), 1.0) < 1e-3);
        let at = |speed: f32| {
            let mut m = Mixer::new(48000);
            let ride = Ride {
                speed,
                airborne: true,
                ..Ride::default()
            };
            rms(&mut m, &ride, 1.0);
            rms(&mut m, &ride, 1.0)
        };
        let (slow, fast) = (at(8.0), at(28.0));
        assert!(slow > 1e-3 && fast > 4.0 * slow, "{slow} then {fast}");
        assert!(fast < 0.5, "and it is not deafening: {fast}");
    }

    #[test]
    fn the_edge_hisses_on_the_snow_and_not_in_the_air() {
        let carve = |airborne: bool| {
            let mut m = Mixer::new(48000);
            let ride = Ride {
                speed: 0.0,
                edge: 1.0,
                airborne,
                riding: true,
            };
            rms(&mut m, &ride, 0.5)
        };
        assert!(carve(false) > 0.02 && carve(true) < 1e-3);
    }

    #[test]
    fn every_cue_sounds_and_ends() {
        for cue in [
            Cue::Tick,
            Cue::Count,
            Cue::Go,
            Cue::Jump,
            Cue::Land(9.0),
            Cue::Trick(1200),
            Cue::Crash,
            Cue::Checkpoint,
            Cue::Finish,
        ] {
            let mut m = Mixer::new(48000);
            m.cue(cue);
            assert!(rms(&mut m, &Ride::default(), 0.02) > 1e-3, "{cue:?} sounds");
            rms(&mut m, &Ride::default(), 1.0);
            assert!(rms(&mut m, &Ride::default(), 0.1) < 1e-4, "{cue:?} ends");
        }
    }

    /// How many times faster than it is heard the radio is made, here:
    /// `cargo test --release -p sb_quest radio_speed -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement, not a check"]
    fn radio_speed() {
        use music::player::Player;
        use music::radio::{EPOCH, Station, wall_parts};
        let mut p = Player::new(1080, 48000.0, Station::parse_list(STATIONS).unwrap());
        let (day, sec) = wall_parts(EPOCH + 9.0 * 86400.0 + 1000.0);
        p.set_params(0.0, day as f32, sec as f32, 1.0, 1.0);
        let (mut l, mut r) = ([0.0f32; 128], [0.0f32; 128]);
        let t = std::time::Instant::now();
        let blocks = 60 * 48000 / 128;
        for _ in 0..blocks {
            p.process(&mut l, &mut r);
        }
        println!("a minute of radio in {:.2} s", t.elapsed().as_secs_f64());
    }
}
