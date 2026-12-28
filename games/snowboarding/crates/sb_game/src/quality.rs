//! How much the game draws: three tiers, so a cheap Android phone gets a
//! frame rate it can ride at, while an iPhone and a desktop draw exactly
//! what they always did.
//!
//! | | High | Medium | Low |
//! |---|---|---|---|
//! | Pixels per CSS pixel, at most | the page's cap (1.5 on touch, 2) | 1.25 | 1 |
//! | Anti-aliasing | 4x MSAA | 4x MSAA | none |
//! | Sun shadows | 2048 map | 1024 map, 40 m | none; a blot under each rider |
//! | Snow, peaks, valley floor | lit per pixel | lit per pixel | lit once, when built (`world::Bake`) |
//! | Snow far from the camera | every row and column | every 2nd past 110 m, 4th past 260 m | every 2nd past 60 m, 4th past 150 m |
//! | Trees, rocks, flags | each its own | its own within 160 m; past it two cones a tree, a mesh a stretch | within 90 m |
//! | Falling snow, spray | all | all | half |
//!
//! High is the game as it was before there were tiers; nothing here may
//! change it. The far snow is the same height function at fewer of the
//! same rows and columns (`world::SnowGrid::mesh`), so what is drawn is still
//! what is ridden.
//!
//! **The pick.** The title menu's QUALITY row asks for a tier, or for
//! AUTO ([`Choice`]); the web keeps the answer for the next visit, and
//! `quality=auto|low|medium|high` in the options overrides what it kept.
//! On AUTO, which is where everybody starts, [`pick`] chooses for the
//! device: everything but an Android phone gets High; an Android phone
//! gets the tier of its GPU's name ([`gpu_class`]), then of its memory and
//! cores. A picked tier (never an asked one, and never off Android) is
//! also *adaptive*: [`Governor`] watches the frame time, and when it stays
//! over budget for four seconds running the game takes a step down
//! ([`Quality::step_down`]): High to Medium to Low, then Low at 0.85 and
//! 0.7 of its pixels a side. It never steps back up by itself: a phone
//! that warmed up and slowed down would only cool and slow again.
//!
//! **The sound.** An Android phone picked below High also gets cheaper
//! sound ([`sound`]), fixed when the page starts (a context keeps the rate
//! and buffer it was made with): 24 kHz on Low, 32 kHz on Medium, and a
//! 0.1 s output buffer on both. The radio's music is nine tenths of the
//! sound thread's work: in Chrome it took 4.5 % of a core of a desktop
//! (a Ryzen 9 9900X) that is ten to twenty times as fast as a cheap
//! phone's, some songs cost twice the average, and a block that composes
//! the next song took 3.6 ms there. The music's cost goes as the sample
//! rate (half at 24 kHz, at the same level within 0.6 dB over forty
//! songs), and the buffer rides out the composing. The price: nothing
//! above 12 kHz (16 on Medium), and every sound 0.1 s later. These were
//! set on 2026-12-26 from those desktop figures, after the announcers
//! crackled on a cheap Android phone that was not at hand to measure:
//! `?stats=1` on such a phone shows its drop-outs, and `rate=` and
//! `latency=` try other figures.

use bevy::prelude::*;
use bevy::render::view::Msaa;

/// A quality tier, lowest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    Low,
    Medium,
    High,
}

/// The sun's shadows in a tier.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadows {
    /// The shadow map's side, pixels.
    pub size: usize,
    /// How far from the camera shadows are drawn, m; `None` leaves the
    /// distance (and the cascades) as the backend has them.
    pub distance: Option<f32>,
}

impl Tier {
    pub const ALL: [Tier; 3] = [Tier::Low, Tier::Medium, Tier::High];

    pub fn key(self) -> &'static str {
        match self {
            Tier::Low => "low",
            Tier::Medium => "medium",
            Tier::High => "high",
        }
    }

    pub fn from_key(k: &str) -> Option<Tier> {
        Tier::ALL.into_iter().find(|t| t.key() == k)
    }

    /// The tier's name on the menu.
    pub fn label(self) -> &'static str {
        match self {
            Tier::Low => "LOW",
            Tier::Medium => "MEDIUM",
            Tier::High => "HIGH",
        }
    }

    /// The most pixels per CSS pixel the canvas is drawn at; `None`: as
    /// many as the page allows.
    pub fn pixel_ratio_cap(self) -> Option<f32> {
        match self {
            Tier::Low => Some(1.0),
            Tier::Medium => Some(1.25),
            Tier::High => None,
        }
    }

    pub fn msaa(self) -> Msaa {
        match self {
            Tier::Low => Msaa::Off,
            Tier::Medium | Tier::High => Msaa::Sample4,
        }
    }

    pub fn shadows(self) -> Option<Shadows> {
        match self {
            Tier::Low => None,
            Tier::Medium => Some(Shadows {
                size: 1024,
                distance: Some(40.0),
            }),
            Tier::High => Some(Shadows {
                size: 2048,
                distance: None,
            }),
        }
    }

    /// The snow, the peaks and the valley floor lit once, when they are
    /// built, and drawn unlit (`world::Bake`): nothing moves the sun.
    pub fn baked(self) -> bool {
        self == Tier::Low
    }

    /// How far from the camera a chunk of snow is drawn at every second,
    /// and at every fourth, row and column; `None`: never.
    pub fn snow_lod(self) -> Option<[f32; 2]> {
        match self {
            Tier::Low => Some([60.0, 150.0]),
            Tier::Medium => Some([110.0, 260.0]),
            Tier::High => None,
        }
    }

    /// How far from the camera a tree, a rock or a flag is drawn as its
    /// own thing (`world::Forest`); `None`: all of them, always.
    pub fn tree_range(self) -> Option<f32> {
        match self {
            Tier::Low => Some(90.0),
            Tier::Medium => Some(160.0),
            Tier::High => None,
        }
    }

    /// The share of the falling snow and of the spray that is drawn.
    pub fn particles(self) -> f32 {
        match self {
            Tier::Low => 0.5,
            Tier::Medium | Tier::High => 1.0,
        }
    }
}

/// What the player asked for, in the menu's QUALITY row or the options: a
/// tier, which then stays, or `None`, AUTO: the device's own ([`pick`]).
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Choice(pub Option<Tier>);

impl Choice {
    /// In the order the menu turns through them.
    pub const ALL: [Choice; 4] = [
        Choice(None),
        Choice(Some(Tier::Low)),
        Choice(Some(Tier::Medium)),
        Choice(Some(Tier::High)),
    ];

    pub fn key(self) -> &'static str {
        self.0.map_or("auto", Tier::key)
    }

    pub fn from_key(k: &str) -> Option<Choice> {
        Choice::ALL.into_iter().find(|c| c.key() == k)
    }

    /// The menu's words for it; AUTO says which tier it is drawing at
    /// (`drawn`), since that is the device's and may have stepped down.
    pub fn label(self, drawn: Tier) -> String {
        match self.0 {
            Some(t) => t.label().into(),
            None => format!("AUTO · {}", drawn.label()),
        }
    }
}

/// Where the web keeps the menu's choice.
#[cfg(target_arch = "wasm32")]
const SAVED: &str = "sb.quality";

#[cfg(target_arch = "wasm32")]
fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

/// The QUALITY the player chose last time (the web keeps it); AUTO if
/// they never did.
pub fn saved() -> Choice {
    #[cfg(target_arch = "wasm32")]
    if let Some(c) = storage()
        .and_then(|s| s.get_item(SAVED).ok().flatten())
        .and_then(|k| Choice::from_key(&k))
    {
        return c;
    }
    Choice::default()
}

fn save(c: Choice) {
    #[cfg(target_arch = "wasm32")]
    if let Some(s) = storage() {
        let _ = s.set_item(SAVED, c.key());
    }
    let _ = c;
}

/// What the page can tell of the device it runs on.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Device {
    /// An Android phone or tablet (the user agent says so).
    pub android: bool,
    /// `navigator.hardwareConcurrency`; 0 unknown.
    pub cores: u32,
    /// `navigator.deviceMemory`, GB: the nearest power of two, and never
    /// more than 8 (a phone of 3 GB says 2, of 4 or 6 says 4); 0 unknown.
    pub memory: f32,
    /// The GPU's name (`UNMASKED_RENDERER_WEBGL`); empty unknown.
    pub renderer: String,
}

/// How strong a GPU is, by its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gpu {
    Weak,
    Middling,
    Strong,
    Unknown,
}

/// The first run of digits after `marker` in `s`, as a number.
fn number_after(s: &str, marker: &str) -> Option<u32> {
    let rest = &s[s.find(marker)? + marker.len()..];
    let digits: String = rest
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

/// A phone GPU's class from its name, as Chrome on Android gives it
/// ("Mali-G52 MC2", "Adreno (TM) 610", "PowerVR Rogue GE8320", or the same
/// inside "ANGLE (ARM, Mali-G52, OpenGL ES 3.2)"). Weak is what a budget
/// phone of 2018 to 2023 has; strong, a flagship's of 2021 on.
pub fn gpu_class(renderer: &str) -> Gpu {
    let r = renderer.to_ascii_lowercase();
    if r.is_empty() {
        return Gpu::Unknown;
    }
    if [
        "swiftshader",
        "llvmpipe",
        "software",
        "powervr",
        "img bxm",
        "vivante",
        "videocore",
    ]
    .iter()
    .any(|k| r.contains(k))
    {
        return Gpu::Weak;
    }
    if r.contains("immortalis") || r.contains("xclipse") {
        return Gpu::Strong;
    }
    if r.contains("adreno") {
        return match number_after(&r, "adreno") {
            Some(n) if n >= 730 => Gpu::Strong,
            Some(n) if n >= 640 => Gpu::Middling,
            Some(_) => Gpu::Weak,
            None => Gpu::Unknown,
        };
    }
    if r.contains("mali-g") {
        // Three digits are the generations after the G7x: G310 and G510
        // are budget parts, G610 up the big ones. Two: G7x big, the rest
        // small.
        return match number_after(&r, "mali-g") {
            Some(n) if n >= 610 => Gpu::Strong,
            Some(n) if n >= 100 => Gpu::Weak,
            Some(n) if n >= 76 => Gpu::Middling,
            Some(_) => Gpu::Weak,
            None => Gpu::Unknown,
        };
    }
    if r.contains("mali") {
        // Mali-T and Mali-4xx: older still.
        return Gpu::Weak;
    }
    Gpu::Unknown
}

/// The tier for a device nobody chose one for. Only an Android phone gets
/// less than High: the game was tuned on an iPhone and on desktops.
pub fn pick(d: &Device) -> Tier {
    if !d.android {
        return Tier::High;
    }
    let little_memory = d.memory > 0.0 && d.memory <= 2.0;
    let some_memory = d.memory > 0.0 && d.memory <= 4.0;
    let few_cores = d.cores > 0 && d.cores <= 4;
    match gpu_class(&d.renderer) {
        Gpu::Weak => Tier::Low,
        _ if little_memory || few_cores => Tier::Low,
        Gpu::Middling => Tier::Medium,
        Gpu::Strong if some_memory => Tier::Medium,
        Gpu::Strong => Tier::High,
        // No name to go by: the middle, and the governor from there.
        Gpu::Unknown => Tier::Medium,
    }
}

/// What the sound's context asks the browser for; `None` is the browser's
/// own, which is all an iPhone, a desktop and an Android phone picked High
/// ever get.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sound {
    /// The output buffer, in seconds: every sound is that much later.
    pub buffer: Option<f32>,
    /// The sample rate, in Hz: nothing above half of it is heard.
    pub rate: Option<f32>,
}

/// The output buffer an Android phone picked below High asks for: about
/// what the music's slowest block (composing a song: 3.6 ms on the
/// desktop of the module's notes) takes on such a phone.
pub const PHONE_SOUND_BUFFER: f32 = 0.1;

/// The sound for a device: what was asked for (`latency=`, `rate=`; 0 asks
/// for the browser's own), else by the tier [`pick`] gives an Android
/// phone. See the module's notes on the sound.
pub fn sound(buffer: Option<f32>, rate: Option<f32>, d: &Device) -> Sound {
    let own = match (d.android, pick(d)) {
        (true, Tier::Low) => Sound {
            buffer: Some(PHONE_SOUND_BUFFER),
            rate: Some(24000.0),
        },
        (true, Tier::Medium) => Sound {
            buffer: Some(PHONE_SOUND_BUFFER),
            rate: Some(32000.0),
        },
        _ => Sound::default(),
    };
    Sound {
        buffer: buffer.or(own.buffer).filter(|s| *s > 0.0),
        rate: rate.or(own.rate).filter(|r| *r > 0.0),
    }
}

/// The render scales a side below Low's one pixel per CSS pixel, the last
/// steps down.
pub const SCALES: [f32; 3] = [1.0, 0.85, 0.7];

/// The quality the game draws at now.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Quality {
    pub tier: Tier,
    /// Picked for the device, not asked for: it steps down when frames
    /// stay slow.
    pub adaptive: bool,
    /// A further scale on the pixels a side (one of [`SCALES`]).
    pub scale: f32,
}

impl Default for Quality {
    fn default() -> Self {
        Quality::fixed(Tier::High)
    }
}

impl Quality {
    /// A tier somebody asked for: it stays.
    pub fn fixed(tier: Tier) -> Quality {
        Quality {
            tier,
            adaptive: false,
            scale: 1.0,
        }
    }

    /// The quality for a device: the tier asked for, else the pick, which
    /// may step down on an Android phone.
    pub fn for_device(asked: Choice, d: &Device) -> Quality {
        match asked.0 {
            Some(t) => Quality::fixed(t),
            None => Quality {
                tier: pick(d),
                adaptive: d.android,
                scale: 1.0,
            },
        }
    }

    /// One step down; false when there is none left.
    pub fn step_down(&mut self) -> bool {
        match self.tier {
            Tier::High => self.tier = Tier::Medium,
            Tier::Medium => self.tier = Tier::Low,
            Tier::Low => {
                let Some(next) = SCALES.iter().copied().find(|s| *s < self.scale - 1e-3) else {
                    return false;
                };
                self.scale = next;
            }
        }
        true
    }

    /// The pixels per CSS pixel to draw at, given the page's own ratio
    /// (the device's, under the page's cap); `None`: leave the canvas as
    /// the page and winit size it, which is High untouched.
    pub fn pixel_ratio(&self, page: f32) -> Option<f32> {
        if self.tier == Tier::High && self.scale >= 1.0 {
            return None;
        }
        let cap = self.tier.pixel_ratio_cap().unwrap_or(page);
        Some(page.min(cap) * self.scale)
    }
}

/// Watches the frame time and says when to step down.
///
/// Frames are averaged over windows of [`Governor::WINDOW`] seconds; two
/// windows running over [`Governor::BUDGET`] ask for a step. A frame longer
/// than a quarter of a second is a hitch or a tab left and come back to,
/// not a frame rate, and is left out; after a step (and at the start)
/// [`Governor::GRACE`] seconds go unjudged, while pipelines are compiled
/// and the world is rebuilt.
#[derive(Resource, Debug, Clone)]
pub struct Governor {
    grace: f32,
    time: f32,
    frames: u32,
    slow_windows: u32,
    /// The last whole window's mean frame time, ms (0 before the first).
    pub frame_ms: f32,
}

impl Default for Governor {
    fn default() -> Self {
        Governor {
            grace: Self::GRACE,
            time: 0.0,
            frames: 0,
            slow_windows: 0,
            frame_ms: 0.0,
        }
    }
}

impl Governor {
    pub const WINDOW: f32 = 2.0;
    /// 36 ms: under 28 frames a second. A phone that holds 30 stays where
    /// it is.
    pub const BUDGET: f32 = 0.036;
    pub const GRACE: f32 = 3.0;
    const HITCH: f32 = 0.25;

    /// Takes a frame of `dt` seconds; true when the game should step down
    /// now.
    pub fn frame(&mut self, dt: f32) -> bool {
        if dt <= 0.0 || dt > Self::HITCH {
            return false;
        }
        if self.grace > 0.0 {
            self.grace -= dt;
            return false;
        }
        self.time += dt;
        self.frames += 1;
        if self.time < Self::WINDOW {
            return false;
        }
        let mean = self.time / self.frames as f32;
        self.frame_ms = mean * 1000.0;
        self.time = 0.0;
        self.frames = 0;
        if mean <= Self::BUDGET {
            self.slow_windows = 0;
            return false;
        }
        self.slow_windows += 1;
        if self.slow_windows < 2 {
            return false;
        }
        self.slow_windows = 0;
        self.grace = Self::GRACE;
        true
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Quality>()
        .init_resource::<Choice>()
        .init_resource::<Device>()
        .init_resource::<Governor>()
        .add_systems(First, (choose, govern).chain())
        .add_systems(Update, apply_camera.before(crate::world::ensure_world));
}

/// The menu's QUALITY row was turned: the quality is made again for the
/// choice (a tier, or the device's own pick from the top), the governor
/// starts over (the world is about to be rebuilt), and the web keeps the
/// choice. The quality the game started with is not touched here: the
/// choice it was made from is not a change.
fn choose(
    choice: Res<Choice>,
    device: Res<Device>,
    mut q: ResMut<Quality>,
    mut g: ResMut<Governor>,
) {
    if !choice.is_changed() || choice.is_added() {
        return;
    }
    *q = Quality::for_device(*choice, &device);
    *g = Governor::default();
    save(*choice);
    info!("quality chosen: {} ({:?})", choice.key(), *q);
}

/// Steps the quality down while frames stay slow (an adaptive quality
/// only), paused runs and all: a pause draws the same scene.
pub(crate) fn govern(time: Res<Time<Real>>, mut q: ResMut<Quality>, mut g: ResMut<Governor>) {
    let slow = g.frame(time.delta_secs());
    if slow && q.adaptive && q.step_down() {
        info!("frames at {:.0} ms: quality down to {:?}", g.frame_ms, *q);
    }
}

/// The tier's anti-aliasing on the camera.
fn apply_camera(q: Res<Quality>, mut cams: Query<&mut Msaa, With<crate::camera::MainCamera>>) {
    for mut msaa in &mut cams {
        if *msaa != q.tier.msaa() {
            *msaa = q.tier.msaa();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn android(renderer: &str, memory: f32, cores: u32) -> Device {
        Device {
            android: true,
            cores,
            memory,
            renderer: renderer.into(),
        }
    }

    #[test]
    fn gpus_are_classed_by_name() {
        for (name, class) in [
            ("Mali-G52 MC2", Gpu::Weak),
            ("ANGLE (ARM, Mali-G57 MC2, OpenGL ES 3.2)", Gpu::Weak),
            ("Mali-T830", Gpu::Weak),
            ("Mali-G310", Gpu::Weak),
            ("Mali-G76 MC4", Gpu::Middling),
            ("Mali-G78", Gpu::Middling),
            ("Mali-G610 MC4", Gpu::Strong),
            ("Mali-G715-Immortalis MC11", Gpu::Strong),
            ("Immortalis-G720", Gpu::Strong),
            ("Adreno (TM) 506", Gpu::Weak),
            ("Adreno (TM) 610", Gpu::Weak),
            ("Adreno (TM) 619", Gpu::Weak),
            ("Adreno (TM) 642L", Gpu::Middling),
            ("Adreno (TM) 660", Gpu::Middling),
            (
                "ANGLE (Qualcomm, Adreno (TM) 740, OpenGL ES 3.2)",
                Gpu::Strong,
            ),
            ("PowerVR Rogue GE8320", Gpu::Weak),
            ("Samsung Xclipse 940", Gpu::Strong),
            (
                "ANGLE (Google, Vulkan 1.3.0 (SwiftShader Device), SwiftShader driver)",
                Gpu::Weak,
            ),
            ("", Gpu::Unknown),
            ("Apple GPU", Gpu::Unknown),
        ] {
            assert_eq!(gpu_class(name), class, "{name}");
        }
    }

    #[test]
    fn only_android_phones_get_less_than_high() {
        // An iPhone, a desktop, whatever they say of themselves.
        for d in [
            Device::default(),
            Device {
                android: false,
                cores: 2,
                memory: 2.0,
                renderer: "Mali-G52".into(),
            },
            Device {
                android: false,
                cores: 6,
                memory: 0.0,
                renderer: "Apple GPU".into(),
            },
        ] {
            assert_eq!(pick(&d), Tier::High, "{d:?}");
            let q = Quality::for_device(Choice::default(), &d);
            assert!(!q.adaptive, "{d:?} never steps down");
            assert_eq!(q.pixel_ratio(1.5), None, "{d:?}: the canvas is the page's");
        }
    }

    #[test]
    fn android_phones_are_picked_by_gpu_then_memory_and_cores() {
        for (d, tier) in [
            (android("Mali-G52 MC2", 4.0, 8), Tier::Low),
            (android("Adreno (TM) 610", 4.0, 8), Tier::Low),
            (android("PowerVR Rogue GE8320", 2.0, 4), Tier::Low),
            (android("Adreno (TM) 660", 8.0, 8), Tier::Medium),
            (android("Mali-G78", 8.0, 8), Tier::Medium),
            // A good GPU held back by its memory, or by two gigabytes.
            (android("Adreno (TM) 740", 4.0, 8), Tier::Medium),
            (android("Adreno (TM) 660", 2.0, 8), Tier::Low),
            (android("Adreno (TM) 740", 8.0, 8), Tier::High),
            (android("Mali-G715-Immortalis MC11", 8.0, 9), Tier::High),
            // No name (a browser that hides it): memory and cores decide.
            (android("", 8.0, 8), Tier::Medium),
            (android("", 4.0, 8), Tier::Medium),
            (android("", 2.0, 8), Tier::Low),
            (android("", 0.0, 4), Tier::Low),
            (android("", 0.0, 0), Tier::Medium),
        ] {
            assert_eq!(pick(&d), tier, "{d:?}");
            assert!(Quality::for_device(Choice::default(), &d).adaptive);
        }
    }

    #[test]
    fn a_weaker_android_phone_gets_cheaper_sound() {
        let (low, medium) = (
            Sound {
                buffer: Some(PHONE_SOUND_BUFFER),
                rate: Some(24000.0),
            },
            Sound {
                buffer: Some(PHONE_SOUND_BUFFER),
                rate: Some(32000.0),
            },
        );
        // Unasked: only an Android phone picked below High.
        for (d, want) in [
            (android("Mali-G52 MC2", 4.0, 8), low),
            (android("", 0.0, 4), low),
            (android("Adreno (TM) 660", 8.0, 8), medium),
            (android("", 0.0, 0), medium),
            (android("Adreno (TM) 740", 8.0, 8), Sound::default()),
            (Device::default(), Sound::default()),
            (
                Device {
                    android: false,
                    cores: 2,
                    memory: 2.0,
                    renderer: "Mali-G52".into(),
                },
                Sound::default(),
            ),
        ] {
            assert_eq!(sound(None, None, &d), want, "{d:?}");
        }
        // Asked: that, on anything, each by itself; 0 is the browser's own.
        let weak = android("Mali-G52 MC2", 4.0, 8);
        let s = sound(Some(0.3), None, &weak);
        assert_eq!((s.buffer, s.rate), (Some(0.3), Some(24000.0)));
        let s = sound(None, Some(48000.0), &weak);
        assert_eq!(
            (s.buffer, s.rate),
            (Some(PHONE_SOUND_BUFFER), Some(48000.0))
        );
        assert_eq!(sound(Some(0.0), Some(0.0), &weak), Sound::default());
        let s = sound(Some(0.3), Some(24000.0), &Device::default());
        assert_eq!((s.buffer, s.rate), (Some(0.3), Some(24000.0)));
        assert_eq!(
            sound(Some(0.0), Some(0.0), &Device::default()),
            Sound::default()
        );
    }

    #[test]
    fn an_asked_tier_stays() {
        let d = android("Mali-G52", 2.0, 4);
        for t in Tier::ALL {
            let q = Quality::for_device(Choice(Some(t)), &d);
            assert_eq!((q.tier, q.adaptive), (t, false));
            assert_eq!(Tier::from_key(t.key()), Some(t));
        }
        assert_eq!(Tier::from_key("auto"), None);
    }

    #[test]
    fn choices_have_keys_and_labels() {
        for c in Choice::ALL {
            assert_eq!(Choice::from_key(c.key()), Some(c));
        }
        assert_eq!(Choice::from_key("auto"), Some(Choice(None)));
        assert_eq!(Choice::from_key("ultra"), None);
        assert_eq!(Choice::default(), Choice(None), "nobody asked: AUTO");
        assert_eq!(Choice(None).label(Tier::Medium), "AUTO · MEDIUM");
        assert_eq!(Choice(Some(Tier::Low)).label(Tier::Low), "LOW");
    }

    #[test]
    fn steps_go_down_to_a_floor() {
        let mut q = Quality::for_device(Choice::default(), &android("Adreno (TM) 740", 8.0, 8));
        let mut seen = vec![(q.tier, q.pixel_ratio(1.5))];
        while q.step_down() {
            seen.push((q.tier, q.pixel_ratio(1.5)));
        }
        assert_eq!(
            seen,
            [
                (Tier::High, None),
                (Tier::Medium, Some(1.25)),
                (Tier::Low, Some(1.0)),
                (Tier::Low, Some(0.85)),
                (Tier::Low, Some(0.7)),
            ]
        );
        // A screen of one pixel per CSS pixel is never drawn at more.
        assert_eq!(Quality::fixed(Tier::Medium).pixel_ratio(1.0), Some(1.0));
    }

    /// Feeds `seconds` of frames of `dt`; how many steps were asked for.
    fn run(g: &mut Governor, dt: f32, seconds: f32) -> u32 {
        (0..(seconds / dt) as usize).filter(|_| g.frame(dt)).count() as u32
    }

    #[test]
    fn the_governor_steps_only_on_sustained_slow_frames() {
        // 60 and 30 frames a second: never.
        for dt in [1.0 / 60.0, 1.0 / 30.0] {
            assert_eq!(run(&mut Governor::default(), dt, 120.0), 0, "{dt}");
        }
        // 20 frames a second: after the grace and two windows, then again
        // every grace and two windows.
        let mut g = Governor::default();
        assert_eq!(run(&mut g, 0.05, 6.9), 0);
        assert_eq!(run(&mut g, 0.05, 0.3), 1);
        assert!((g.frame_ms - 50.0).abs() < 0.5);
        assert_eq!(run(&mut g, 0.05, 7.2), 1);
        // One slow window between fast ones is not sustained.
        let mut g = Governor::default();
        run(&mut g, 1.0 / 60.0, 4.0);
        assert_eq!(run(&mut g, 0.05, 2.5), 0);
        assert_eq!(run(&mut g, 1.0 / 60.0, 30.0), 0);
        // Hitches (a rebuilt world, a tab come back to) are not frames.
        let mut g = Governor::default();
        assert_eq!((0..400).filter(|_| g.frame(0.4)).count(), 0);
    }
}
