//! The characters' recorded lines: IMA ADPCM WAV clips (`audio/voices/`,
//! made by `tools/voices/render.py`), decoded once at startup on a
//! low-priority thread and handed to the audio thread lock-free.
//!
//! A [`ClipBank`] has one write-once slot per script line
//! (`vp_sim::lines::ALL`). The loader publishes each clip with a Release
//! store; the mixer reads it with an Acquire load and never frees it: clips
//! live as long as the bank, and the bank's last `Arc` drops on the main
//! thread after the audio stream has stopped (as [`crate::TrackBank`]'s).
//! A line with no clip (not recorded yet, or recorded from different words
//! than the script now has) stays empty, and the client babbles instead.

use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

/// A decoded mono clip.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    /// Its sample rate, Hz.
    pub rate: u32,
    pub samples: Box<[i16]>,
}

impl Clip {
    /// Its length, s.
    pub fn secs(&self) -> f32 {
        self.samples.len() as f32 / self.rate.max(1) as f32
    }
}

const STEPS: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449,
    494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272,
    2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493,
    10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];
const INDEX_STEP: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// Decodes a mono IMA ADPCM WAV (format tag 0x11, as ffmpeg's
/// `adpcm_ima_wav` writes): each block a 4-byte header (the first sample
/// and the step index) and then two 4-bit codes a byte, low nibble first.
/// A `fact` chunk, if there is one, trims the last block's padding.
pub fn decode_ima_wav(b: &[u8]) -> Result<Clip, String> {
    if b.get(0..4) != Some(b"RIFF") || b.get(8..12) != Some(b"WAVE") {
        return Err("not a RIFF WAVE file".into());
    }
    let (mut fmt, mut data, mut frames) = (None, None, None);
    let mut at = 12;
    while at + 8 <= b.len() {
        let id = &b[at..at + 4];
        let len = u32_at(b, at + 4).ok_or("bad chunk")? as usize;
        let body = at + 8;
        let end = body.saturating_add(len).min(b.len());
        match id {
            b"fmt " => fmt = Some(&b[body..end]),
            b"data" => data = Some(&b[body..end]),
            b"fact" => frames = u32_at(b, body),
            _ => {}
        }
        at = body.saturating_add(len + (len & 1));
    }
    let fmt = fmt.ok_or("no fmt chunk")?;
    let data = data.ok_or("no data chunk")?;
    let tag = u16_at(fmt, 0).ok_or("short fmt")?;
    let channels = u16_at(fmt, 2).ok_or("short fmt")?;
    let rate = u32_at(fmt, 4).ok_or("short fmt")?;
    let block = u16_at(fmt, 12).ok_or("short fmt")? as usize;
    let bits = u16_at(fmt, 14).ok_or("short fmt")?;
    if tag != 0x11 || bits != 4 {
        return Err(format!("not IMA ADPCM (tag {tag:#x}, {bits} bits)"));
    }
    if channels != 1 {
        return Err(format!("{channels} channels; voice clips are mono"));
    }
    if block < 5 {
        return Err(format!("block of {block} bytes"));
    }
    let mut out = Vec::with_capacity(data.len() * 2 + data.len() / block + 1);
    for chunk in data.chunks(block) {
        if chunk.len() < 4 {
            break;
        }
        let mut pred = i16::from_le_bytes([chunk[0], chunk[1]]) as i32;
        let mut index = (chunk[2] as i32).clamp(0, 88);
        out.push(pred as i16);
        for &byte in &chunk[4..] {
            for code in [byte & 0x0f, byte >> 4] {
                // The exact form (as ffmpeg decodes), not the shift-and-add
                // approximation, which is off by a little.
                let step = STEPS[index as usize];
                let diff = ((2 * (code & 7) as i32 + 1) * step) >> 3;
                pred = if code & 8 != 0 {
                    pred - diff
                } else {
                    pred + diff
                }
                .clamp(-32768, 32767);
                index = (index + INDEX_STEP[(code & 7) as usize]).clamp(0, 88);
                out.push(pred as i16);
            }
        }
    }
    if let Some(n) = frames {
        out.truncate(n as usize);
    }
    Ok(Clip {
        rate,
        samples: out.into_boxed_slice(),
    })
}

/// Write-once slots for every script line's clip, shared by the loader
/// thread and the audio thread.
pub struct ClipBank {
    slots: Box<[AtomicPtr<Clip>]>,
    stop: AtomicBool,
}

impl ClipBank {
    /// `lines` empty slots (one per `vp_sim::lines::ALL`).
    pub fn new(lines: usize) -> Self {
        Self {
            slots: (0..lines)
                .map(|_| AtomicPtr::new(ptr::null_mut()))
                .collect(),
            stop: AtomicBool::new(false),
        }
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// Puts `clip` in slot `line` (once). Returns `false`, dropping `clip`
    /// on the caller's thread, if the slot is out of range or taken.
    pub fn publish(&self, line: usize, clip: Box<Clip>) -> bool {
        let Some(slot) = self.slots.get(line) else {
            return false;
        };
        let raw = Box::into_raw(clip);
        if slot
            .compare_exchange(ptr::null_mut(), raw, Ordering::Release, Ordering::Relaxed)
            .is_ok()
        {
            true
        } else {
            // SAFETY: `raw` came from `Box::into_raw` just now and was never
            // shared, since the exchange failed.
            unsafe { drop(Box::from_raw(raw)) };
            false
        }
    }

    /// Line `line`'s clip, once loaded. Never allocates or locks.
    #[inline]
    pub fn get(&self, line: usize) -> Option<&Clip> {
        let p = self.slots.get(line)?.load(Ordering::Acquire);
        // SAFETY: a non-null slot was published once from `Box::into_raw`
        // and is freed only in `Drop`, which needs `&mut self`.
        (!p.is_null()).then(|| unsafe { &*p })
    }

    pub fn has(&self, line: usize) -> bool {
        self.get(line).is_some()
    }

    /// How many clips are loaded.
    pub fn ready(&self) -> usize {
        (0..self.slots.len()).filter(|&k| self.has(k)).count()
    }

    /// Asks the loader to stop.
    pub fn request_stop(&self) {
        self.stop.store(true, Ordering::Release);
    }

    pub fn is_stopped(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }
}

impl Drop for ClipBank {
    fn drop(&mut self) {
        for slot in self.slots.iter_mut() {
            let p = *slot.get_mut();
            if !p.is_null() {
                // SAFETY: published once from `Box::into_raw`; we have the
                // bank exclusively.
                unsafe { drop(Box::from_raw(p)) };
            }
        }
    }
}

/// From `audio/voices/index.json` (`{"clips": {"<id>": {"text": ...}}}`),
/// each clip's id and the words it was recorded from.
pub fn index_texts(json: &str) -> Result<Vec<(String, String)>, String> {
    let v = mini_json::parse(json)?;
    let clips = v.get("clips").ok_or("no \"clips\"")?;
    let mini_json::Value::Object(entries) = clips else {
        return Err("\"clips\" is not an object".into());
    };
    Ok(entries
        .iter()
        .filter_map(|(id, c)| match c.get("text") {
            Some(mini_json::Value::Str(t)) => Some((id.clone(), t.clone())),
            _ => None,
        })
        .collect())
}

fn load_clips_iter<'a>(
    bank: &ClipBank,
    script: impl Iterator<Item = (&'a str, &'a str)>,
    read: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> usize {
    let Some(index) = read("voices/index.json").and_then(|b| String::from_utf8(b).ok()) else {
        return 0;
    };
    let Ok(texts) = index_texts(&index) else {
        return 0;
    };
    let mut loaded = 0;
    for (k, (line_id, line_text)) in script.enumerate() {
        if bank.is_stopped() {
            break;
        }
        let current = texts.iter().any(|(id, t)| id == line_id && t == line_text);
        if !current {
            continue;
        }
        let Some(bytes) = read(&format!("voices/{line_id}.wav")) else {
            continue;
        };
        if let Ok(clip) = decode_ima_wav(&bytes)
            && bank.publish(k, Box::new(clip))
        {
            loaded += 1;
        }
    }
    loaded
}

/// Loads every script line's clip into `bank`: reads `voices/index.json`
/// and `voices/<id>.wav` through `read` (a path under `audio/`), and
/// publishes each clip recorded from the line's current words. Returns how
/// many it loaded. Meant for a low-priority thread ([`spawn_clip_loader`]).
pub fn load_clips(bank: &ClipBank, read: &dyn Fn(&str) -> Option<Vec<u8>>) -> usize {
    load_clips_iter(
        bank,
        vp_sim::lines::ALL.iter().map(|l| (l.id, l.text)),
        read,
    )
}

/// Loads clips into `bank` for an arbitrary `script` of `(id, text)` pairs,
/// mapping slot `k` to `script[k]`.
pub fn load_clips_for(
    bank: &ClipBank,
    script: &[(&str, &str)],
    read: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> usize {
    load_clips_iter(bank, script.iter().copied(), read)
}

/// Loads the clips on a low-priority background thread.
#[cfg(not(target_arch = "wasm32"))]
pub fn spawn_clip_loader(
    bank: std::sync::Arc<ClipBank>,
    read: impl Fn(&str) -> Option<Vec<u8>> + Send + 'static,
) -> std::io::Result<std::thread::JoinHandle<usize>> {
    std::thread::Builder::new()
        .name("vp-voice-clips".to_owned())
        .spawn(move || {
            crate::output::lower_thread_priority();
            load_clips(&bank, &read)
        })
}

/// Loads clips for an arbitrary `(id, text)` script on a low-priority background thread.
#[cfg(not(target_arch = "wasm32"))]
pub fn spawn_clip_loader_for(
    bank: std::sync::Arc<ClipBank>,
    script: Vec<(String, String)>,
    read: impl Fn(&str) -> Option<Vec<u8>> + Send + 'static,
) -> std::io::Result<std::thread::JoinHandle<usize>> {
    std::thread::Builder::new()
        .name("voice-clips".to_owned())
        .spawn(move || {
            crate::output::lower_thread_priority();
            let refs: Vec<(&str, &str)> = script
                .iter()
                .map(|(id, text)| (id.as_str(), text.as_str()))
                .collect();
            load_clips_for(&bank, &refs, &read)
        })
}

/// Reads `audio/` files from a folder on disk (the desktop, tests).
pub fn read_from(dir: std::path::PathBuf) -> impl Fn(&str) -> Option<Vec<u8>> + Send + 'static {
    move |rel| std::fs::read(dir.join(rel)).ok()
}

/// Just enough JSON for the clip index: objects, arrays, strings, numbers,
/// booleans and null.
mod mini_json {
    #[derive(Debug, PartialEq)]
    pub enum Value {
        Object(Vec<(String, Value)>),
        Array(Vec<Value>),
        Str(String),
        Num(f64),
        Bool(bool),
        Null,
    }

    impl Value {
        pub fn get(&self, key: &str) -> Option<&Value> {
            match self {
                Value::Object(e) => e.iter().find(|(k, _)| k == key).map(|(_, v)| v),
                _ => None,
            }
        }
    }

    pub fn parse(s: &str) -> Result<Value, String> {
        let mut p = P {
            b: s.as_bytes(),
            at: 0,
        };
        let v = p.value()?;
        p.ws();
        if p.at != p.b.len() {
            return Err(format!("trailing text at {}", p.at));
        }
        Ok(v)
    }

    struct P<'a> {
        b: &'a [u8],
        at: usize,
    }

    impl P<'_> {
        fn ws(&mut self) {
            while self.at < self.b.len() && self.b[self.at].is_ascii_whitespace() {
                self.at += 1;
            }
        }

        fn eat(&mut self, c: u8) -> Result<(), String> {
            self.ws();
            if self.b.get(self.at) == Some(&c) {
                self.at += 1;
                Ok(())
            } else {
                Err(format!("expected '{}' at {}", c as char, self.at))
            }
        }

        fn value(&mut self) -> Result<Value, String> {
            self.ws();
            match self.b.get(self.at) {
                Some(b'{') => {
                    self.at += 1;
                    let mut e = Vec::new();
                    self.ws();
                    if self.b.get(self.at) == Some(&b'}') {
                        self.at += 1;
                        return Ok(Value::Object(e));
                    }
                    loop {
                        self.ws();
                        let k = self.string()?;
                        self.eat(b':')?;
                        e.push((k, self.value()?));
                        self.ws();
                        match self.b.get(self.at) {
                            Some(b',') => self.at += 1,
                            Some(b'}') => {
                                self.at += 1;
                                return Ok(Value::Object(e));
                            }
                            _ => return Err(format!("expected ',' or '}}' at {}", self.at)),
                        }
                    }
                }
                Some(b'[') => {
                    self.at += 1;
                    let mut a = Vec::new();
                    self.ws();
                    if self.b.get(self.at) == Some(&b']') {
                        self.at += 1;
                        return Ok(Value::Array(a));
                    }
                    loop {
                        a.push(self.value()?);
                        self.ws();
                        match self.b.get(self.at) {
                            Some(b',') => self.at += 1,
                            Some(b']') => {
                                self.at += 1;
                                return Ok(Value::Array(a));
                            }
                            _ => return Err(format!("expected ',' or ']' at {}", self.at)),
                        }
                    }
                }
                Some(b'"') => Ok(Value::Str(self.string()?)),
                Some(b't') if self.b[self.at..].starts_with(b"true") => {
                    self.at += 4;
                    Ok(Value::Bool(true))
                }
                Some(b'f') if self.b[self.at..].starts_with(b"false") => {
                    self.at += 5;
                    Ok(Value::Bool(false))
                }
                Some(b'n') if self.b[self.at..].starts_with(b"null") => {
                    self.at += 4;
                    Ok(Value::Null)
                }
                Some(_) => {
                    let start = self.at;
                    while self.at < self.b.len()
                        && matches!(
                            self.b[self.at],
                            b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'
                        )
                    {
                        self.at += 1;
                    }
                    std::str::from_utf8(&self.b[start..self.at])
                        .ok()
                        .and_then(|t| t.parse().ok())
                        .map(Value::Num)
                        .ok_or_else(|| format!("bad value at {start}"))
                }
                None => Err("unexpected end".into()),
            }
        }

        fn string(&mut self) -> Result<String, String> {
            if self.b.get(self.at) != Some(&b'"') {
                return Err(format!("expected a string at {}", self.at));
            }
            self.at += 1;
            let mut out = String::new();
            loop {
                let start = self.at;
                while self.at < self.b.len() && !matches!(self.b[self.at], b'"' | b'\\') {
                    self.at += 1;
                }
                out.push_str(
                    std::str::from_utf8(&self.b[start..self.at]).map_err(|e| e.to_string())?,
                );
                match self.b.get(self.at) {
                    Some(b'"') => {
                        self.at += 1;
                        return Ok(out);
                    }
                    Some(b'\\') => {
                        let c = *self.b.get(self.at + 1).ok_or("unexpected end")?;
                        self.at += 2;
                        match c {
                            b'n' => out.push('\n'),
                            b't' => out.push('\t'),
                            b'r' => out.push('\r'),
                            b'b' => out.push('\u{8}'),
                            b'f' => out.push('\u{c}'),
                            b'u' => {
                                let hex = |p: &mut Self| -> Result<u32, String> {
                                    let h = p.b.get(p.at..p.at + 4).ok_or("short \\u")?;
                                    p.at += 4;
                                    u32::from_str_radix(
                                        std::str::from_utf8(h).map_err(|e| e.to_string())?,
                                        16,
                                    )
                                    .map_err(|e| e.to_string())
                                };
                                let mut cp = hex(self)?;
                                if (0xD800..0xDC00).contains(&cp)
                                    && self.b[self.at..].starts_with(b"\\u")
                                {
                                    self.at += 2;
                                    let lo = hex(self)?;
                                    cp =
                                        0x10000 + ((cp - 0xD800) << 10) + (lo.wrapping_sub(0xDC00));
                                }
                                out.push(char::from_u32(cp).unwrap_or('\u{fffd}'));
                            }
                            other => out.push(other as char),
                        }
                    }
                    _ => return Err("unterminated string".into()),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TONE: &[u8] = include_bytes!("../tests/data/tone-ima.wav");
    const TONE_PCM: &[u8] = include_bytes!("../tests/data/tone-ima.s16");

    #[test]
    fn decodes_ima_adpcm_as_ffmpeg_does() {
        let clip = decode_ima_wav(TONE).expect("decodes");
        assert_eq!(clip.rate, 24_000);
        // 0.15 s at 24 kHz, as the fact chunk says.
        assert_eq!(clip.samples.len(), 3600);
        let want: Vec<i16> = TONE_PCM
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| i16::from_le_bytes(c))
            .collect();
        assert_eq!(&clip.samples[..], &want[..3600], "bit-exact with ffmpeg");
        let peak = clip.samples.iter().map(|s| s.unsigned_abs()).max().unwrap();
        assert!(peak > 3_000, "the tone is there: {peak}");
    }

    #[test]
    fn refuses_what_it_cannot_play() {
        assert!(decode_ima_wav(b"nonsense").is_err());
        let mut pcm = TONE.to_vec();
        pcm[20] = 1; // format tag: plain PCM
        assert!(decode_ima_wav(&pcm).is_err());
    }

    #[test]
    fn reads_the_index() {
        let j = r#"{"voices": {"maren": "x"}, "clips": {
            "maren-intro-1": {"text": "Hi, \"you\".é", "voice": "a", "secs": 3.5},
            "tinker-intro-1": {"text": "Beep", "voice": "b", "secs": 1}
        }}"#;
        let t = index_texts(j).unwrap();
        assert_eq!(
            t,
            [
                ("maren-intro-1".into(), "Hi, \"you\".é".into()),
                ("tinker-intro-1".into(), "Beep".into())
            ]
        );
    }

    #[test]
    fn loads_only_clips_recorded_from_the_current_words() {
        use vp_sim::lines;
        let a = lines::MAREN_INTRO_1;
        let b = lines::MAREN_INTRO_2;
        let index = format!(
            r#"{{"clips": {{"{}": {{"text": "{}"}}, "{}": {{"text": "Old words."}}}}}}"#,
            a.id, a.text, b.id
        );
        let read = move |rel: &str| -> Option<Vec<u8>> {
            match rel {
                "voices/index.json" => Some(index.clone().into_bytes()),
                r if r.ends_with(".wav") => Some(TONE.to_vec()),
                _ => None,
            }
        };
        let bank = ClipBank::new(lines::ALL.len());
        assert_eq!(load_clips(&bank, &read), 1);
        assert!(bank.has(a.index()));
        assert!(!bank.has(b.index()), "recorded from other words");
        assert_eq!(bank.ready(), 1);
        // Write-once.
        assert!(!bank.publish(a.index(), Box::new(decode_ima_wav(TONE).unwrap())));
    }

    #[test]
    fn loads_custom_script_into_sized_bank() {
        let script = [("custom.1", "Hello world."), ("custom.2", "Second line.")];
        let index = r#"{"clips": {
            "custom.1": {"text": "Hello world."},
            "custom.2": {"text": "Stale words."}
        }}"#;
        let read = move |rel: &str| -> Option<Vec<u8>> {
            match rel {
                "voices/index.json" => Some(index.as_bytes().to_vec()),
                "voices/custom.1.wav" | "voices/custom.2.wav" => Some(TONE.to_vec()),
                _ => None,
            }
        };
        let bank = ClipBank::new(script.len());
        assert_eq!(load_clips_for(&bank, &script, &read), 1);
        assert!(bank.has(0));
        assert!(!bank.has(1));
    }
}
