//! The world and the hands in it.
//!
//! **Hands** are dynamic bodies chased by their controllers: every step each
//! is given the velocity that would put it on its controller by the step's
//! end, so it moves at once in open air but stops at a table or a wall (the
//! solver won't let it in), and pushes props with its weight. A hand held
//! back further than `Tuning::hand_snap` gives up and jumps to its
//! controller; the renderer draws a ghost at the controller while it lags.
//!
//! **Grabbing**: closing the grip with a prop within `grab_radius` of the
//! palm joins it to the hand with a fixed joint, where it was, unless the
//! prop has a grip of its own (`PropKind::grip`: the markers), which it
//! snaps to. Opening the grip lets go with the
//! controller's velocity, averaged over `throw_window`, at the prop's centre.
//!
//! **Gravity gloves**: an open hand points; the prop nearest the middle of a
//! cone (and in sight) is aimed at. Closing the grip locks it; a flick of the
//! wrist (or a tug back) launches it on an arc that lands in the palm, and a
//! hand still closed when it arrives catches it.
//!
//! **Fixtures** (`model::Joint`: a door, drawers, a lever, a valve) are
//! props on a joint to the room, taken only at their handles. Held, one
//! follows its controller along its joint (the hand stays on the handle,
//! the ghost showing where the controller went); let go, it keeps its
//! speed, slows by its friction and settles into its detents; a door
//! latches shut.
//!
//! Everything else is in the stations: push buttons (station 1), a can that
//! crushes in a tight grip and a bucket that is worn if let go upside down
//! over the head (station 2), and the whiteboard (station 6): a marker's
//! tip on the board lays down ink, a stroke a touch, and the eraser rubs
//! it out.

use std::collections::VecDeque;

use glam::{Quat, Vec2, Vec3};
use rapier3d::prelude::*;

use crate::model::{self, Model, Motion, Prim};

mod archery;
mod destruct;
mod drones;
mod fire;
mod handful;
mod harpoon;
mod impact;
pub use impact::{HitKind, ImpactView, MAX_IMPACTS};
mod rope;
mod talk;
pub use destruct::MAX_DEBRIS;
pub use drones::{DroneView, StunOrbView};
pub use fire::FlameView;
pub use harpoon::{HOOK_LINE, HookAim, HookView};
pub use rope::RopeView;
mod armory;
pub use archery::ArcheryStats;
mod lane;
use crate::room::{self, PropKind, PropSpawn};
use crate::{LEFT, Pose, RIGHT, Tuning};
pub use armory::BACKPACK_START;
pub use lane::LaneStats;

type RPose = rapier3d::prelude::Pose;

pub(crate) fn rv(v: Vec3) -> Vector {
    Vector::new(v.x, v.y, v.z)
}
pub(crate) fn gv(v: Vector) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}
fn rq(q: Quat) -> Rotation {
    Rotation::from_xyzw(q.x, q.y, q.z, q.w)
}
fn gq(q: Rotation) -> Quat {
    Quat::from_xyzw(q.x, q.y, q.z, q.w)
}
fn to_r(p: Pose) -> RPose {
    RPose::from_parts(rv(p.position), rq(p.rotation))
}
fn to_g(p: &RPose) -> Pose {
    Pose::new(gv(p.translation), gq(p.rotation))
}

const GRAVITY: Vec3 = Vec3::new(0.0, -9.81, 0.0);

const G_WORLD: Group = Group::GROUP_1;
const G_PROP: Group = Group::GROUP_2;
const G_HAND: Group = Group::GROUP_3;
const G_BUTTON: Group = Group::GROUP_4;

fn groups(member: Group, filter: Group) -> InteractionGroups {
    InteractionGroups::new(member, filter, InteractionTestMode::And)
}
fn world_groups() -> InteractionGroups {
    groups(G_WORLD, G_PROP | G_HAND)
}
fn prop_groups(hands: bool) -> InteractionGroups {
    let f = G_WORLD | G_PROP | G_BUTTON;
    groups(G_PROP, if hands { f | G_HAND } else { f })
}
fn hand_groups() -> InteractionGroups {
    groups(G_HAND, G_WORLD | G_PROP | G_BUTTON)
}
fn cap_groups() -> InteractionGroups {
    groups(G_BUTTON, G_HAND | G_PROP)
}

/// The turn from a controller's grip pose to the hand's own frame, degrees
/// about the grip's Z: the right hand's palm faces left (-X) holding a
/// controller, the left's right, and the hand frame has its palm down.
pub const HAND_ROLL_DEG: f32 = 90.0;

fn side_sign(h: usize) -> f32 {
    if h == RIGHT { 1.0 } else { -1.0 }
}

/// The grip pose to the hand frame: first the turn that lowers the fingers
/// from the handle's axis to where the fist points (`pitch_deg`,
/// [`Tuning::hand_pitch_deg`]), about the grip's own X (through the palm:
/// the handle leans from the fist in the palm's plane), then the roll that
/// lines the hand frame's palm up with the real one.
fn grip_to_hand(h: usize, pitch_deg: f32) -> Quat {
    Quat::from_rotation_x(-pitch_deg.to_radians())
        * Quat::from_rotation_z(-side_sign(h) * HAND_ROLL_DEG.to_radians())
}

/// In the hand frame (palm down, -Y; fingers ahead, -Z): the point a
/// grabbed prop is held at, under the palm.
pub const GRAB_POINT: Vec3 = Vec3::new(0.0, -0.025, -0.02);
/// The fist's box (centre, half extents) and the pointing finger's capsule.
const PALM_CENTER: Vec3 = Vec3::new(0.0, -0.002, -0.012);
const PALM_HALF: Vec3 = Vec3::new(0.042, 0.03, 0.055);
const FINGER_RADIUS: f32 = 0.011;
/// The index finger's knuckle-to-tip, its x the hand's side times this.
const FINGER_X: f32 = 0.028;
const FINGER_FROM: f32 = -0.065;
const FINGER_TO: f32 = -0.105;
const HAND_MASS: f32 = 2.0;

/// Where a worn bucket sits on the head: above the eyes, upside down.
fn worn_offset() -> Pose {
    Pose::new(
        Vec3::new(0.0, 0.07, 0.0),
        Quat::from_rotation_x(std::f32::consts::PI),
    )
}

/// One controller this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HandInput {
    /// The controller's grip pose in the world; `None` while untracked.
    pub pose: Option<Pose>,
    /// 0..1.
    pub grip: f32,
    pub trigger: f32,
    /// The lower face button (A on the right, X on the left), held.
    pub button: bool,
}

impl HandInput {
    /// The controller pose that puts hand `h`'s own frame (palm down,
    /// fingers ahead) at `hand`, with the default hand pitch: for scripts
    /// and tests.
    pub fn from_hand(h: usize, hand: Pose, grip: f32) -> Self {
        Self {
            pose: Some(Pose::new(
                hand.position,
                (hand.rotation * grip_to_hand(h, crate::tuning::HAND_PITCH_DEG).inverse())
                    .normalize(),
            )),
            grip,
            trigger: 0.0,
            button: false,
        }
    }
}

/// Both controllers and the head, in the world.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    pub hands: [HandInput; 2],
    pub head: Pose,
}

impl Input {
    fn lerp(&self, to: &Input, t: f32) -> Input {
        let mut out = *to;
        for h in 0..2 {
            if let (Some(a), Some(b)) = (self.hands[h].pose, to.hands[h].pose) {
                out.hands[h].pose = Some(a.lerp(b, t));
            }
        }
        out.head = self.head.lerp(to.head, t);
        out
    }
}

/// Something that happened, for haptics, sound and the log.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Grab {
        hand: usize,
        prop: usize,
    },
    /// Let go, at this speed, m/s.
    Release {
        hand: usize,
        prop: usize,
        speed: f32,
    },
    /// The gloves launched a prop from this far.
    Pull {
        hand: usize,
        prop: usize,
        distance: f32,
    },
    Catch {
        hand: usize,
        prop: usize,
        distance: f32,
    },
    /// A pulled prop that wasn't caught.
    Miss {
        hand: usize,
        prop: usize,
        distance: f32,
    },
    Button {
        button: usize,
        on: bool,
    },
    Crush {
        prop: usize,
    },
    Wear {
        prop: usize,
    },
    /// A hand met something at this speed.
    Bump {
        hand: usize,
        speed: f32,
    },
    /// A marker came off the board, ending a stroke: how many points, how
    /// long, m, and its tip's top speed, m/s.
    Stroke {
        prop: usize,
        points: usize,
        length: f32,
        top_speed: f32,
    },
    /// The eraser rubbed some ink out.
    Erase {
        prop: usize,
    },
    /// A fixture settled into a detent, or a door latched: at this
    /// position on its joint.
    Snap {
        prop: usize,
        x: f32,
    },
    /// A ratchet clicked (the valve wheel), at this position.
    Click {
        prop: usize,
        x: f32,
    },
    /// A pistol fired: what the round hit (a prop) and how far, m.
    Shot {
        hand: usize,
        gun: usize,
        hit: Option<usize>,
        distance: f32,
    },
    /// The trigger pulled with nothing in the chamber.
    DryFire {
        gun: usize,
    },
    /// The last round fired: the slide locks back.
    Empty {
        gun: usize,
    },
    /// A magazine went into a pistol, or was ejected from it.
    Seat {
        gun: usize,
        mag: usize,
    },
    Eject {
        gun: usize,
        mag: usize,
    },
    /// The slide was racked (or a magazine seated with the slide back):
    /// whether a round is now chambered.
    Chamber {
        gun: usize,
        chambered: bool,
    },
    /// Something went into the backpack (rounds in it now), or a magazine
    /// came out with this many rounds (and this many left).
    Stash {
        prop: usize,
        rounds: u32,
    },
    Unstash {
        prop: usize,
        rounds: u32,
        left: u32,
    },
    /// The backpack had no rounds for a magazine.
    BackpackEmpty {
        hand: usize,
    },
    /// Something went into a wrist pocket (on this hand).
    Pocket {
        prop: usize,
        hand: usize,
    },
    /// A pistol went into the holster on a hip ([`crate::LEFT`] or
    /// [`crate::RIGHT`]).
    Holster {
        prop: usize,
        hip: usize,
    },
    /// The lane's plates, all knocked down, came back up.
    PlatesUp,
    /// An arrow out of the quiver into this hand.
    Quiver {
        hand: usize,
        arrow: usize,
    },
    Nock {
        arrow: usize,
        bow: usize,
    },
    /// An arrow away, drawn back so far, m, at this speed, m/s.
    Loose {
        arrow: usize,
        draw: f32,
        speed: f32,
    },
    /// An arrow met something (a prop, or the room).
    ArrowHit {
        arrow: usize,
        hit: Option<usize>,
    },
    /// A balloon popped, this far from the stand.
    Pop {
        balloon: usize,
        distance: f32,
    },
    BalloonBack {
        balloon: usize,
    },
    /// A harpoon fired its hook.
    HookOut {
        hand: usize,
    },
    /// The hook bit in anchor plate `anchor` of the level's
    /// (`Sim::anchors`), this far out.
    Hooked {
        anchor: usize,
        distance: f32,
    },
    /// The hook met something it can't hold (or ran out of line).
    HookRefused {
        at: Vec3,
        distance: f32,
    },
    /// The hook is back in its tube.
    Reeled,
    /// An arrow tip caught fire after holding in a fire source.
    ArrowIgnite {
        arrow: usize,
    },
    /// A burning arrow's flame went out.
    ArrowExtinguish {
        arrow: usize,
    },
    /// A flammable prop started burning.
    Ignite {
        prop: usize,
    },
    /// A burnt flammable prop collapsed/broke.
    BurnCollapse {
        prop: usize,
    },
    /// A signal beacon was lit.
    BeaconLit {
        beacon: usize,
    },
    /// A rope arrow attached to a surface or prop.
    RopeAttach {
        arrow: usize,
        target: Option<usize>,
    },
    /// A rope was pulled hand-over-hand.
    RopePull {
        rope: usize,
        length: f32,
    },
    /// A drawbridge swung down flat and latched.
    DrawbridgeDown {
        prop: usize,
    },
    /// Two ends of a zipline were rigged.
    ZiplineRigged {
        zipline: usize,
    },
    /// The player grabbed a zipline with both hands and started traversing.
    ZiplineStart {
        from: Vec3,
        to: Vec3,
    },
    /// A padlock broke off a door/locker hasp.
    PadlockBreak {
        padlock: usize,
        door: usize,
    },
    /// A breakable prop shattered into debris.
    Shatter {
        prop: usize,
    },
    /// A drone began its 1 s firing telegraph.
    DroneTelegraph {
        drone: usize,
        at: Vec3,
    },
    /// A drone fired a stun orb.
    DroneShot {
        drone: usize,
        at: Vec3,
    },
    /// A drone took a hit (remaining hp).
    DroneHit {
        drone: usize,
        hp: u32,
    },
    /// A small drone broke into debris.
    DroneDestroyed {
        drone: usize,
        at: Vec3,
    },
    /// A carrier drone weak point broke (remaining weak points).
    CarrierWeakPoint {
        remaining: u32,
        at: Vec3,
    },
    /// The carrier drone was destroyed.
    CarrierDestroyed {
        at: Vec3,
    },
    /// A stun orb was shot down mid-air.
    OrbShot {
        at: Vec3,
    },
    /// Player wrist shield absorbed a stun orb hit.
    ShieldHit {
        remaining: u32,
    },
    /// Shield hit zero: short 3 s stun and wave restart.
    PlayerStunned,
    /// A minigame started or transitioned to playing.
    MinigameStart {
        id: crate::minigame::MinigameId,
    },
    /// A minigame was won.
    MinigameWin {
        id: crate::minigame::MinigameId,
        score: u32,
    },
    /// A minigame was lost (Beacon Ridge's storm closed the pass).
    MinigameLost {
        id: crate::minigame::MinigameId,
    },
    /// Dialogue advanced to a line spoken by `speaker`.
    DialogueNext {
        speaker: crate::minigame::CharacterId,
    },
    /// A hub portal button was pressed.
    Portal {
        target_station: usize,
    },
    /// A shot struck something (`hit`: a prop, or the room) at `at`: every
    /// weapon's every hit, with how hard it knocked, N·s.
    Impact {
        at: Vec3,
        kind: HitKind,
        hit: Option<usize>,
        force: f32,
    },
}

/// A line of ink on the level's board: its points in the board's plane
/// (`Sim::board`: `room::BOARD` in the playground; right and up from its
/// centre, m), sampled every step the tip touched.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub color: [u8; 3],
    pub points: Vec<Vec2>,
    pub length: f32,
    pub top_speed: f32,
}

/// The most ink points the board keeps; past it the oldest strokes fade.
pub const MAX_INK: usize = 20_000;
/// How close the tip's centre comes to the board (past its own radius) to
/// ink, m; a jump longer than `INK_JUMP` (a hand snapping to its controller,
/// not a fast stroke: 18 m/s at 120 steps a second) starts a new stroke.
const INK_GAP: f32 = 0.004;
const INK_JUMP: f32 = 0.15;
/// The least a tip moves between kept points, m.
const INK_STEP: f32 = 0.0012;

/// The gloves' record: pulls and catches by distance, a metre a bucket.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PullStats {
    pub pulls: [u32; 10],
    pub catches: [u32; 10],
}

impl PullStats {
    fn bucket(d: f32) -> usize {
        (d.max(0.0) as usize).min(9)
    }

    /// `2 m 3/4  4 m 1/2 …`: the metres with any pulls.
    pub fn line(&self) -> String {
        let mut s = Vec::new();
        for m in 0..10 {
            if self.pulls[m] > 0 {
                s.push(format!("{m} m {}/{}", self.catches[m], self.pulls[m]));
            }
        }
        if s.is_empty() {
            "no pulls".into()
        } else {
            format!("catches: {}", s.join(", "))
        }
    }
}

struct Held {
    prop: usize,
    /// The joint to the hand; none for a fixture, which follows the
    /// controller along its own joint.
    joint: Option<ImpulseJointHandle>,
}

/// A prop on a joint to the room, and where along it it is.
struct Fixture {
    joint: model::Joint,
    /// The joint's anchor and axis in the world, and the prop's pose at 0.
    anchor: Vec3,
    axis: Vec3,
    zero: Pose,
    /// Its position (unwound: a wheel's turns add up).
    x: f32,
    latched: bool,
    /// The detent it last settled in, and the ratchet's last tooth.
    settled: Option<usize>,
    tooth: i32,
    grasp: Option<Grasp>,
}

/// A fixture in a hand.
struct Grasp {
    /// The hand's pose on the fixture.
    hand: Pose,
    /// Where the controller asks the joint to be, and (a hinge) the
    /// controller's last angle about the axis or (a slide) its position
    /// along it when taken.
    goal: f32,
    last: f32,
}

impl Fixture {
    /// The prop's pose at position `x`.
    fn pose_at(&self, x: f32) -> Pose {
        match self.joint.motion {
            Motion::Hinge => {
                let turn = Quat::from_axis_angle(self.axis, x);
                Pose::new(
                    self.anchor + turn * (self.zero.position - self.anchor),
                    turn * self.zero.rotation,
                )
            }
            Motion::Slide => Pose::new(self.zero.position + self.axis * x, self.zero.rotation),
        }
    }

    /// The controller's measure along the joint: its angle about the axis
    /// (a hinge; `None` too near the axis to tell) or its distance along it.
    fn measure(&self, at: Vec3) -> Option<f32> {
        let r = at - self.anchor;
        match self.joint.motion {
            Motion::Hinge => {
                let flat = r - self.axis * r.dot(self.axis);
                if flat.length() < 0.03 {
                    return None;
                }
                let u = self.axis.any_orthonormal_vector();
                let w = self.axis.cross(u);
                Some(flat.dot(w).atan2(flat.dot(u)))
            }
            Motion::Slide => Some(r.dot(self.axis)),
        }
    }
}

/// An angle wrapped into -π..π.
fn wrap(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

struct Hand {
    body: RigidBodyHandle,
    colliders: [ColliderHandle; 2],
    /// The controller, in the hand's own frame, this step.
    target: Option<Pose>,
    grip: f32,
    trigger: f32,
    closed: bool,
    pressed: bool,
    opened: bool,
    held: Option<Held>,
    /// The targets of the last steps, newest last.
    history: VecDeque<Pose>,
    /// A prop within reach of the palm, the one pointed at, and the one
    /// locked by closing on it.
    hover: Option<usize>,
    aim: Option<usize>,
    lock: Option<usize>,
    touching: bool,
    /// The face button now and pressed this step; the trigger pulled (a
    /// shot waits for it to come back).
    button: bool,
    button_pressed: bool,
    trigger_pulled: bool,
    /// Racking a pistol's slide, or steadying one the other hand holds
    /// (and, holding a steadied pistol, where the hand is kept).
    rack: Option<armory::Rack>,
    support: Option<armory::Support>,
    steady: Option<Pose>,
    /// The strongest haptic of this frame, 0..1.
    buzz: f32,
    /// The place an empty hand is in where closing it does something
    /// (a slide to rack, the backpack): a tick on the way in.
    cue: Option<armory::Cue>,
    /// Holding a sticky thing: how long the grip has been squeezed again
    /// (it goes at [`Tuning::release_hold`]); `None` until a new squeeze.
    letting_go: Option<f32>,
}

struct Flight {
    hand: usize,
    t: f32,
    total: f32,
    distance: f32,
}

struct Prop {
    spawn: PropSpawn,
    body: RigidBodyHandle,
    collider: ColliderHandle,
    held_by: Option<usize>,
    worn: bool,
    crushed: bool,
    crush: f32,
    flight: Option<Flight>,
    /// Until this step, the hands pass through it (just let go of).
    hands_off_until: u64,
    /// A marker's stroke while its tip is on the board, and how far the tip
    /// was from the board the step before.
    stroke: Option<usize>,
    tip_gap: f32,
    fixture: Option<Fixture>,
    /// Rounds in it (a magazine, a box); in the backpack, out of sight; in
    /// a wrist pocket (of this hand); seated in a pistol.
    rounds: u32,
    stashed: bool,
    pocket: Option<usize>,
    /// Carried in a hand's handful (`tuck`): the hand, and where in it.
    tucked: Option<(usize, Pose)>,
    seated: Option<usize>,
    gun: Option<armory::Gun>,
    /// An arrow on a string, in the air or stuck.
    arrow: Option<archery::Arrow>,
    /// The step an arrow was last shot.
    shot_at: u64,
    /// Locked by a padlock (fixture cannot open until unlocked).
    locked: bool,
    /// Last world position captured immediately before hiding (`hide()`), so
    /// SFX for hidden props (`Pop`, `Shatter`, `BurnCollapse`) still spatialize
    /// where the event happened.
    last_world_pos: Option<Vec3>,
    /// Too much for a gravity glove (`set_callable`): never aimed at.
    uncallable: bool,
    /// Never taken by a hand nor called (`set_takeable`): a game moves
    /// it itself.
    untakeable: bool,
    /// A thing a rope arrow is meant for (`set_rope_target`).
    rope_target: bool,
    /// An arrow loosed within this many degrees of it flies to it
    /// (`set_aim_assist`).
    assist: f32,
    /// Where a game's balloon floats instead of where it started
    /// (`steer_balloon`).
    float_home: Option<Vec3>,
    /// How fast its home moves from `float_home` on, since `float_t`.
    float_v: Vec3,
    float_t: f32,
}

struct Button {
    spawn: room::ButtonSpawn,
    cap: RigidBodyHandle,
    rest_y: f32,
    pressed: bool,
    on: bool,
}

/// A prop as drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PropView {
    pub kind: PropKind,
    pub pose: Pose,
    pub color: [u8; 3],
    pub crushed: bool,
    pub held: Option<usize>,
    pub worn: bool,
    /// Within reach of an open hand, pointed at, locked onto, in flight.
    pub hover: bool,
    pub aimed: bool,
    pub locked: bool,
    pub flying: bool,
    /// Where it is along its joint (a fixture), or how far a pistol's
    /// slide is back.
    pub x: Option<f32>,
    /// In the backpack: not drawn.
    pub hidden: bool,
    /// Rounds in it (a magazine; a pistol: in its magazine, plus one
    /// chambered).
    pub rounds: u32,
    /// Locked by a padlock (cannot open yet).
    pub padlocked: bool,
    /// Currently burning (flame VFX / crackle).
    pub burning: bool,
    /// Charring / collapse progress in `0.0..=1.0`.
    pub burn_progress: f32,
    /// Ephemeral debris fragment.
    pub is_debris: bool,
    /// A pistol with rounds in its magazine and none chambered: its slide
    /// wants racking (drawn glowing); `rack_near`, a hand is on it.
    pub needs_rack: bool,
    pub rack_near: bool,
}

/// A hand as drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HandView {
    /// The hand body, in the hand frame (palm down, fingers -Z); `None`
    /// untracked.
    pub pose: Option<Pose>,
    /// Where the controller is (the ghost, where the hand lags).
    pub target: Option<Pose>,
    pub grip: f32,
    pub trigger: f32,
    /// How far the hand is held back from its controller, m.
    pub lag: f32,
    /// The prop pointed at or locked, for the beam.
    pub beam_to: Option<Vec3>,
    pub locked: bool,
    pub holding: bool,
}

/// A button as drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonView {
    pub cap: Pose,
    pub base: Vec3,
    pub lamp: Vec3,
    pub color: [u8; 3],
    pub on: bool,
}

/// The playground.
pub struct Sim {
    pub world: PhysicsWorld,
    pub tuning: Tuning,
    ground: RigidBodyHandle,
    hands: [Hand; 2],
    props: Vec<Prop>,
    buttons: Vec<Button>,
    head: Pose,
    steps: u64,
    acc: f32,
    last: Option<Input>,
    /// The bodies' poses before the last step and how far into the next
    /// the frame's time is: what is drawn is between.
    prev: Vec<Pose>,
    alpha: f32,
    /// What happened during the last `advance`.
    pub events: Vec<Event>,
    pub stats: PullStats,
    strokes: Vec<Stroke>,
    ink_rev: u64,
    /// The surface that takes ink (`room::Level::board`).
    board: Option<room::Board>,
    /// Rounds in the backpack.
    backpack: u32,
    pub lane: LaneStats,
    /// How long every plate has been down, s.
    plates_down: f32,
    pub archery: ArcheryStats,
    /// Popped balloons, and when.
    popped: Vec<(usize, f32)>,
    hook: Option<harpoon::Hook>,
    /// The level's anchor plates (`room::Level::anchors`).
    anchors: Vec<room::Anchor>,
    /// Which way the body faces: the head's yaw, followed slowly (the
    /// holsters go with it, not with every glance).
    pub(crate) body_yaw: f32,
    pub(crate) bow_game: crate::minigame::MinigameTracker,
    pub(crate) gun_game: crate::minigame::MinigameTracker,
    pub(crate) dialogue: crate::minigame::DialogueQueue,
    pub(crate) characters: crate::minigame::CharacterTracker,
    /// Whether each hand was touching a guide character last step.
    pub(crate) guide_touch: [bool; 2],
    pub(crate) stun_timer: f32,
    fire: fire::FireState,
    impacts: impact::Impacts,
    talk: talk::Talk,
    rope: rope::RopeState,
    destruct: destruct::DestructState,
    drones: drones::DroneState,
    pub(crate) bow_area_state: crate::bow_area::BowAreaState,
    pub(crate) gun_area_state: crate::gun_area::GunAreaState,
    /// Built as the playground (`new`): its balloons, portals, guides and
    /// two story areas run. A level of a game's own (`with_level`) has
    /// none of them.
    playground: bool,
}

impl Sim {
    /// The playground: its room of stations and its two story areas.
    pub fn new(tuning: Tuning) -> Self {
        Self::build(tuning, &room::Level::playground(), true)
    }

    /// A world of a game's own: `level`'s pieces, props and buttons, with
    /// the hands and every interaction of the playground (grabbing,
    /// throwing, the gloves, the bow and its arrows, the pistol, hits) but
    /// none of its stations, portals, guides or story areas. Station
    /// numbers (`PropSpawn::station`) are the level's own: `reset_station`
    /// puts back the props that carry one.
    pub fn with_level(tuning: Tuning, level: &room::Level) -> Self {
        Self::build(tuning, level, false)
    }

    /// Whether this is the playground's own world (`new`).
    pub fn is_playground(&self) -> bool {
        self.playground
    }

    fn build(tuning: Tuning, level: &room::Level, playground: bool) -> Self {
        let mut world = PhysicsWorld::new();
        world.gravity = rv(GRAVITY);
        world.integration_parameters.dt = tuning.dt();
        let ground = world.insert_body(RigidBodyBuilder::fixed());
        for p in level.pieces.iter().copied() {
            // A whiteboard is slick: a marker glides on it.
            let friction = if p.surface == room::Surface::Board {
                0.05
            } else {
                0.8
            };
            let tag: u128 = if p.surface.walkable() {
                1
            } else if p.surface == room::Surface::RopeHold {
                2
            } else {
                0
            };
            world.insert_collider(
                ColliderBuilder::cuboid(p.half.x, p.half.y, p.half.z)
                    .position(RPose::from_parts(rv(p.center), rq(p.turn)))
                    .user_data(tag)
                    .friction(friction)
                    .collision_groups(world_groups()),
                Some(ground),
            );
        }
        let hands = [LEFT, RIGHT].map(|h| Self::make_hand(&mut world, h));
        let mut props = Vec::new();
        for spawn in level.props.iter().copied() {
            let joint = spawn.kind.joint();
            // Fixtures are steered along their joints every step, weightless.
            let free = spawn.kind != PropKind::Orb && joint.is_none();
            let body = world.insert_body(
                RigidBodyBuilder::dynamic()
                    .pose(to_r(spawn.pose()))
                    .ccd_enabled(joint.is_none())
                    .angular_damping(if joint.is_some() {
                        0.0
                    } else if spawn.kind.is_morsel() {
                        // Small round things in a dish roll less than
                        // marbles do.
                        3.0
                    } else {
                        0.2
                    })
                    .gravity_scale(if free { 1.0 } else { 0.0 })
                    .can_sleep(free),
            );
            let collider = world.insert_collider(
                prop_collider(spawn.kind, false).collision_groups(prop_groups(true)),
                Some(body),
            );
            let fixture = joint.map(|j| {
                let zero = spawn.pose();
                // The joint's frame: its X along the axis.
                let frame = Pose::new(j.anchor, Quat::from_rotation_arc(Vec3::X, j.axis));
                let mask = match j.motion {
                    Motion::Hinge => JointAxesMask::LOCKED_REVOLUTE_AXES,
                    Motion::Slide => JointAxesMask::LOCKED_PRISMATIC_AXES,
                };
                let joint = GenericJointBuilder::new(mask)
                    .local_frame1(to_r(zero.then(frame)))
                    .local_frame2(to_r(frame))
                    .contacts_enabled(false);
                world.insert_impulse_joint(ground, body, joint);
                let f = Fixture {
                    joint: j,
                    anchor: zero.apply(j.anchor),
                    axis: zero.rotation * j.axis,
                    zero,
                    x: j.start,
                    latched: j.latch && j.start.abs() < 0.03,
                    settled: None,
                    tooth: 0,
                    grasp: None,
                };
                world.bodies[body].set_position(to_r(f.pose_at(j.start)), false);
                f
            });
            props.push(Prop {
                spawn,
                body,
                collider,
                held_by: None,
                worn: false,
                crushed: false,
                crush: 0.0,
                flight: None,
                hands_off_until: 0,
                stroke: None,
                tip_gap: f32::INFINITY,
                fixture,
                rounds: match spawn.kind {
                    PropKind::Model(m) => m.rounds(),
                    _ => 0,
                },
                stashed: false,
                pocket: None,
                tucked: None,
                seated: None,
                gun: (spawn.kind == PropKind::Model(Model::Pistol)).then(armory::Gun::default),
                arrow: None,
                shot_at: 0,
                locked: false,
                last_world_pos: None,
                uncallable: false,
                untakeable: false,
                rope_target: false,
                assist: 0.0,
                float_home: None,
                float_v: Vec3::ZERO,
                float_t: 0.0,
            });
        }
        let mut buttons = Vec::new();
        for spawn in level.buttons.iter().copied() {
            let b = room::BUTTON_BASE;
            world.insert_collider(
                ColliderBuilder::cuboid(b.x, b.y, b.z)
                    .translation(rv(spawn.at - Vec3::Y * b.y))
                    .collision_groups(world_groups()),
                Some(ground),
            );
            let rest = spawn.at + Vec3::Y * room::BUTTON_CAP.y;
            let cap = world.insert_body(
                RigidBodyBuilder::dynamic()
                    .translation(rv(rest))
                    .gravity_scale(0.0)
                    .can_sleep(false),
            );
            let c = room::BUTTON_CAP;
            world.insert_collider(
                ColliderBuilder::cuboid(c.x, c.y, c.z)
                    .mass(0.03)
                    .collision_groups(cap_groups()),
                Some(cap),
            );
            let joint = PrismaticJointBuilder::new(Vector::Y)
                .local_anchor1(rv(rest))
                .local_anchor2(Vector::ZERO)
                .limits([-room::BUTTON_TRAVEL, 0.0])
                .motor_position(0.0, 3000.0, 80.0);
            world.insert_impulse_joint(ground, cap, joint);
            buttons.push(Button {
                spawn,
                cap,
                rest_y: rest.y,
                pressed: false,
                on: false,
            });
        }
        let mut sim = Self {
            world,
            tuning,
            ground,
            hands,
            props,
            buttons,
            head: Pose::at(Vec3::new(0.0, 1.6, 0.0)),
            steps: 0,
            acc: 0.0,
            last: None,
            prev: Vec::new(),
            alpha: 1.0,
            events: Vec::new(),
            stats: PullStats::default(),
            strokes: Vec::new(),
            board: level.board,
            ink_rev: 0,
            backpack: BACKPACK_START,
            lane: LaneStats::default(),
            plates_down: 0.0,
            archery: ArcheryStats::default(),
            popped: Vec::new(),
            hook: None,
            anchors: level.anchors.clone(),
            body_yaw: 0.0,
            bow_game: crate::minigame::MinigameTracker::new(
                crate::minigame::MinigameId::Bow,
                vec![
                    crate::minigame::Objective::new("beacon1", "Light the Watchtower Beacon"),
                    crate::minigame::Objective::new("drawbridge", "Lower the Valley Drawbridge"),
                    crate::minigame::Objective::new("beacon2", "Light the Mid-Ridge Beacon"),
                    crate::minigame::Objective::new("zipline", "Ride the Line to the Field"),
                    crate::minigame::Objective::new("beacon3", "Light the Landing Beacons"),
                ],
            ),
            gun_game: crate::minigame::MinigameTracker::new(
                crate::minigame::MinigameId::Gun,
                vec![
                    crate::minigame::Objective::new("lockers", "Open the Supply & Breaker Lockers"),
                    crate::minigame::Objective::new("power", "Restore Depot Relay Power"),
                    crate::minigame::Objective::new("waves", "Clear Rogue Drone Waves"),
                    crate::minigame::Objective::new("carrier", "Disable the Heavy Carrier Drone"),
                ],
            )
            .with_shield(3),
            dialogue: crate::minigame::DialogueQueue::new(),
            characters: crate::minigame::CharacterTracker::new(),
            guide_touch: [false; 2],
            stun_timer: 0.0,
            fire: fire::FireState::default(),
            impacts: impact::Impacts::default(),
            talk: talk::Talk::default(),
            rope: rope::RopeState::default(),
            destruct: destruct::DestructState::default(),
            drones: drones::DroneState::default(),
            bow_area_state: crate::bow_area::BowAreaState::default(),
            gun_area_state: crate::gun_area::GunAreaState::default(),
            playground,
        };
        for i in 0..sim.props.len() {
            if sim.props[i].spawn.stashed {
                sim.hide(i);
            }
        }
        sim.balloons_start();
        if playground {
            sim.init_bow_area();
            sim.init_gun_area();
        }
        sim.prev = sim.poses();
        sim
    }

    fn make_hand(world: &mut PhysicsWorld, h: usize) -> Hand {
        let s = side_sign(h);
        let body = world.insert_body(
            RigidBodyBuilder::dynamic()
                .translation(Vector::new(0.25 * s, 1.0, -0.2))
                .gravity_scale(0.0)
                .ccd_enabled(true)
                .can_sleep(false),
        );
        let palm = world.insert_collider(
            ColliderBuilder::cuboid(PALM_HALF.x, PALM_HALF.y, PALM_HALF.z)
                .translation(rv(PALM_CENTER))
                .mass(HAND_MASS)
                .friction(1.0)
                .collision_groups(hand_groups()),
            Some(body),
        );
        let x = -s * FINGER_X;
        let finger = world.insert_collider(
            ColliderBuilder::capsule_from_endpoints(
                Vector::new(x, 0.015, FINGER_FROM),
                Vector::new(x, 0.015, FINGER_TO),
                FINGER_RADIUS,
            )
            .mass(0.1)
            .friction(1.0)
            .collision_groups(hand_groups()),
            Some(body),
        );
        Hand {
            body,
            colliders: [palm, finger],
            target: None,
            grip: 0.0,
            trigger: 0.0,
            closed: false,
            pressed: false,
            opened: false,
            held: None,
            history: VecDeque::new(),
            hover: None,
            aim: None,
            lock: None,
            touching: false,
            buzz: 0.0,
            cue: None,
            button: false,
            button_pressed: false,
            letting_go: None,
            trigger_pulled: false,
            rack: None,
            support: None,
            steady: None,
        }
    }

    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// Seconds simulated.
    pub fn time(&self) -> f32 {
        self.steps as f32 * self.tuning.dt()
    }

    pub fn prop_count(&self) -> usize {
        self.props.len()
    }

    /// This frame's strongest haptic for hand `h`, 0..1.
    pub fn buzz(&self, h: usize) -> f32 {
        self.hands[h].buzz
    }

    /// What hand `h` holds.
    pub fn holding(&self, h: usize) -> Option<usize> {
        self.hands[h].held.as_ref().map(|x| x.prop)
    }

    /// Whether prop `i` stays in the hand with the grip let go
    /// ([`Model::sticky`]).
    pub fn is_sticky(&self, i: usize) -> bool {
        matches!(self.props[i].spawn.kind, PropKind::Model(m) if m.sticky())
    }

    pub fn prop_pose(&self, i: usize) -> Pose {
        to_g(self.world.bodies[self.props[i].body].position())
    }

    /// World position where a prop event occurred (`last_world_pos` if hidden,
    /// otherwise current body pose).
    pub fn event_prop_pos(&self, i: usize) -> Vec3 {
        if self.props[i].stashed
            && let Some(pos) = self.props[i].last_world_pos
        {
            return pos;
        }
        self.prop_pose(i).position
    }

    pub(crate) fn is_drawbridge(&self, c: ColliderHandle) -> bool {
        self.props.iter().any(|p| {
            p.collider == c && p.spawn.kind == PropKind::Model(crate::model::Model::Drawbridge)
        })
    }

    pub(crate) fn is_drawbridge_walkable(&self, c: ColliderHandle) -> bool {
        self.props.iter().any(|p| {
            p.collider == c
                && p.spawn.kind == PropKind::Model(crate::model::Model::Drawbridge)
                && p.fixture.as_ref().is_some_and(|f| f.latched)
        })
    }

    pub fn prop_velocity(&self, i: usize) -> Vec3 {
        gv(self.world.bodies[self.props[i].body].linvel())
    }

    pub fn prop_kind(&self, i: usize) -> PropKind {
        self.props[i].spawn.kind
    }

    /// The props that start at station `s`.
    pub fn props_of(&self, s: usize) -> Vec<usize> {
        (0..self.props.len())
            .filter(|&i| self.props[i].spawn.station == s)
            .collect()
    }

    /// Where the head is in the world, as of the last step.
    pub fn head(&self) -> Pose {
        self.head
    }

    pub fn hand_pose(&self, h: usize) -> Pose {
        to_g(self.world.bodies[self.hands[h].body].position())
    }

    /// Where hand `h` catches and holds, in the world.
    pub fn palm(&self, h: usize) -> Vec3 {
        self.hand_pose(h).apply(GRAB_POINT)
    }

    pub fn button_on(&self, b: usize) -> bool {
        self.buttons[b].on
    }

    pub fn button_depth(&self, b: usize) -> f32 {
        let btn = &self.buttons[b];
        btn.rest_y - self.world.bodies[btn.cap].translation().y
    }

    pub fn is_worn(&self, i: usize) -> bool {
        self.props[i].worn
    }

    /// The surface that takes ink in this level (`room::Level::board`):
    /// the playground's whiteboard, a game's own sheet, or none.
    pub fn board(&self) -> Option<room::Board> {
        self.board
    }

    /// The ink on the board ([`Sim::board`]), in its plane.
    pub fn strokes(&self) -> &[Stroke] {
        &self.strokes
    }

    /// Goes up whenever the ink changes: redraw it then.
    pub fn ink_rev(&self) -> u64 {
        self.ink_rev
    }

    pub fn is_crushed(&self, i: usize) -> bool {
        self.props[i].crushed
    }

    /// The prop hand `h` points at, and the one it has locked.
    pub fn aim(&self, h: usize) -> Option<usize> {
        self.hands[h].aim
    }

    pub fn lock(&self, h: usize) -> Option<usize> {
        self.hands[h].lock
    }

    /// `dt` seconds of a frame whose controllers ended at `input`: as many
    /// fixed steps as fit, the controllers moved evenly between the last
    /// frame's input and this one's.
    pub fn advance(&mut self, dt: f32, input: &Input) {
        self.events.clear();
        for h in &mut self.hands {
            h.buzz = 0.0;
        }
        let step = self.tuning.dt();
        self.acc += dt.clamp(0.0, 0.1);
        let most = (0.1 / step) as usize;
        let n = ((self.acc / step) as usize).min(most);
        let from = self.last.unwrap_or(*input);
        for k in 0..n {
            if k + 1 == n {
                self.prev = self.poses();
            }
            let i = from.lerp(input, (k + 1) as f32 / n as f32);
            self.step(&i);
        }
        if n > 0 {
            self.acc -= n as f32 * step;
            self.last = Some(*input);
        }
        if n == most {
            self.acc = self.acc.min(step);
        }
        self.alpha = (self.acc / step).clamp(0.0, 1.0);
    }

    /// Moves the hands, what they hold and the controllers' history by
    /// `delta` (a pose in the world): the player was turned or moved, and
    /// the hands go with them rather than being dragged.
    pub fn shift(&mut self, delta: Pose) {
        // A fixture stays where it is: let go of it.
        for h in 0..2 {
            if self
                .holding(h)
                .is_some_and(|p| self.props[p].fixture.is_some())
            {
                self.release(h, false);
            }
        }
        // What rests on a held thing (lunch on a tray) goes with it.
        let riders = self.riders();
        for h in 0..2 {
            let mut bodies = vec![self.hands[h].body];
            if let Some(held) = &self.hands[h].held {
                bodies.push(self.props[held.prop].body);
                if h == 0 || self.hands[0].held.as_ref().map(|o| o.prop) != Some(held.prop) {
                    bodies.extend(
                        riders
                            .iter()
                            .filter(|&&(on, _)| on == held.prop)
                            .map(|&(_, r)| self.props[r].body),
                    );
                }
            }
            for b in bodies {
                let p = delta.then(to_g(self.world.bodies[b].position()));
                let body = &mut self.world.bodies[b];
                body.set_position(to_r(p), true);
                let (v, w) = (gv(body.linvel()), gv(body.angvel()));
                body.set_linvel(rv(delta.rotation * v), true);
                body.set_angvel(rv(delta.rotation * w), true);
            }
            let hand = &mut self.hands[h];
            for p in &mut hand.history {
                *p = delta.then(*p);
            }
            if let Some(t) = &mut hand.target {
                *t = delta.then(*t);
            }
        }
        self.shift_sling(delta);
        if let Some(last) = &mut self.last {
            for hi in &mut last.hands {
                if let Some(p) = &mut hi.pose {
                    *p = delta.then(*p);
                }
            }
            last.head = delta.then(last.head);
        }
        self.prev = self.poses();
    }

    /// The loose props resting on a held one, or on one of those (a pile):
    /// (the held prop, the one on it).
    fn riders(&self) -> Vec<(usize, usize)> {
        let mut out: Vec<(usize, usize)> = Vec::new();
        let mut under: Vec<(usize, usize)> = self
            .hands
            .iter()
            .filter_map(|h| h.held.as_ref().map(|held| (held.prop, held.prop)))
            .collect();
        for _ in 0..3 {
            let mut next = Vec::new();
            for &(root, p) in &under {
                let c = self.props[p].collider;
                let base = gv(self.world.bodies[self.props[p].body].translation());
                // Over it, not beside it.
                let aabb = self.world.colliders[c].compute_aabb();
                let over = |at: Vec3| {
                    at.x > aabb.mins.x
                        && at.x < aabb.maxs.x
                        && at.z > aabb.mins.z
                        && at.z < aabb.maxs.z
                };
                for pair in self.world.narrow_phase.contact_pairs_with(c) {
                    if !pair.has_any_active_contact() {
                        continue;
                    }
                    let other = if pair.collider1 == c {
                        pair.collider2
                    } else {
                        pair.collider1
                    };
                    let Some(r) = self.props.iter().position(|q| q.collider == other) else {
                        continue;
                    };
                    let q = &self.props[r];
                    let body = &self.world.bodies[q.body];
                    let at = gv(body.translation());
                    let above = at.y > base.y && over(at);
                    let taken =
                        out.iter().any(|&(_, o)| o == r) || under.iter().any(|&(_, o)| o == r);
                    if q.held_by.is_none() && body.is_dynamic() && above && !taken {
                        out.push((root, r));
                        next.push((root, r));
                    }
                }
            }
            if next.is_empty() {
                break;
            }
            under = next;
        }
        out
    }

    /// Puts prop `i` back where it started, as it started (out of any hand,
    /// pocket or pistol, uncrushed, its joint at its start).
    fn reset_prop(&mut self, i: usize) {
        if let Some(h) = self.props[i].held_by {
            self.release(h, false);
        }
        for hand in &mut self.hands {
            for slot in [&mut hand.aim, &mut hand.lock, &mut hand.hover] {
                if *slot == Some(i) {
                    *slot = None;
                }
            }
        }
        if self.props[i].crushed {
            self.set_crushed(i, false);
        }
        let p = &mut self.props[i];
        p.worn = false;
        p.flight = None;
        p.crush = 0.0;
        p.stroke = None;
        p.pocket = None;
        p.tucked = None;
        p.seated = None;
        p.stashed = false;
        p.last_world_pos = None;
        p.rounds = match p.spawn.kind {
            PropKind::Model(m) => m.rounds(),
            _ => 0,
        };
        if let Some(g) = &mut p.gun {
            *g = armory::Gun::default();
        }
        p.arrow = None;
        let mut pose = to_r(p.spawn.pose());
        if let Some(f) = &mut p.fixture {
            f.x = f.joint.start;
            f.latched = f.joint.latch && f.joint.start.abs() < 0.03;
            f.settled = None;
            f.tooth = 0;
            f.grasp = None;
            pose = to_r(f.pose_at(f.x));
        }
        let (body, collider) = (p.body, p.collider);
        let b = &mut self.world.bodies[body];
        b.set_body_type(RigidBodyType::Dynamic, true);
        b.set_position(pose, true);
        b.set_linvel(Vector::ZERO, true);
        b.set_angvel(Vector::ZERO, true);
        self.world.colliders[collider].set_collision_groups(prop_groups(true));
    }

    /// Puts prop `i` alone back where it started (a game's level: a thing
    /// that was unmade comes back on its stand). One that starts stashed is
    /// hidden again; its ropes are cut.
    pub fn put_back(&mut self, i: usize) {
        self.show_prop(i);
        if self.props[i].spawn.stashed {
            self.hide(i);
        }
        self.prev = self.poses();
    }

    /// Brings prop `i` into the world where it starts, whether or not it
    /// starts stashed: a thing a game makes appear.
    pub fn show_prop(&mut self, i: usize) {
        self.remove_pull_ropes_for_target(i);
        self.popped.retain(|&(b, _)| b != i);
        self.reset_prop(i);
        if self.is(i, Model::Balloon) {
            let at = self.float_home(i, self.time());
            self.float_balloon(i, at);
        }
        self.prev = self.poses();
    }

    /// Brings prop `i` into the world at `pose`, moving at `v`: a thing a
    /// game makes appear somewhere of its own choosing (food falling out
    /// of a hand). Out of any hand and off any rope, as `show_prop` leaves
    /// it.
    pub fn place_prop(&mut self, i: usize, pose: Pose, v: Vec3) {
        self.show_prop(i);
        let b = &mut self.world.bodies[self.props[i].body];
        b.set_position(to_r(pose), true);
        if b.is_dynamic() {
            b.set_linvel(rv(v), true);
        }
        self.prev = self.poses();
    }

    /// Floats a game's balloon `i` about `at` (bobbing, as at its start),
    /// its home moving on at `v` from now until it is steered again: a game
    /// steers its balloons a frame at a time, and they go smoothly between
    /// (and an arrow's aim assist leads them). `None` floats it, still,
    /// where it started.
    pub fn steer_balloon(&mut self, i: usize, at: Option<Vec3>, v: Vec3) {
        // The present: the last step's time and what has built up since,
        // as the caller's clock has it.
        let now = self.time() + self.acc;
        let p = &mut self.props[i];
        p.float_home = at;
        p.float_v = if at.is_some() { v } else { Vec3::ZERO };
        p.float_t = now;
    }

    /// Where game balloon `i`'s home is at time `t`.
    pub(crate) fn float_home(&self, i: usize, t: f32) -> Vec3 {
        let p = &self.props[i];
        match p.float_home {
            Some(at) => at + p.float_v * (t - p.float_t),
            None => p.spawn.at,
        }
    }

    /// Takes prop `i` out of the world: out of any hand, off any rope, out
    /// of sight and touch until it is put back (`put_back`).
    pub fn vanish(&mut self, i: usize) {
        self.props[i].arrow = None;
        self.unsling(i);
        self.hide(i);
    }

    /// Fixes prop `i` at `pose` for good (until it is put back): out of any
    /// hand, off any rope, a part of the level that hands and props meet.
    pub fn fix_prop(&mut self, i: usize, pose: Pose) {
        self.detach_prop_from_hands(i);
        self.remove_pull_ropes_for_target(i);
        let p = &mut self.props[i];
        p.hands_off_until = 0;
        let (body, collider) = (p.body, p.collider);
        let b = &mut self.world.bodies[body];
        b.set_body_type(RigidBodyType::KinematicPositionBased, true);
        b.set_position(to_r(pose), true);
        b.set_linvel(Vector::ZERO, true);
        b.set_angvel(Vector::ZERO, true);
        self.world.colliders[collider].set_collision_groups(prop_groups(true));
    }

    /// Moves a fixed prop (`fix_prop`) to `pose` over the next step.
    pub fn move_fixed(&mut self, i: usize, pose: Pose) {
        let b = &mut self.world.bodies[self.props[i].body];
        if b.is_kinematic() {
            b.set_next_kinematic_position(to_r(pose));
        }
    }

    /// Sets a loose prop's velocity (a current carrying it, a gust): its
    /// spin is left as it is. Nothing happens to one that is held or fixed.
    pub fn set_prop_velocity(&mut self, i: usize, v: Vec3) {
        if self.props[i].held_by.is_some() {
            return;
        }
        let b = &mut self.world.bodies[self.props[i].body];
        if b.is_dynamic() {
            b.set_linvel(rv(v), true);
        }
    }

    /// Whether a gravity glove can call prop `i` (it can, unless a game
    /// says otherwise: a thing too heavy for a hand, which wants a rope).
    /// One that is not callable is never aimed at.
    pub fn set_callable(&mut self, i: usize, callable: bool) {
        self.props[i].uncallable = !callable;
    }

    /// Whether a hand may take prop `i` or a glove call it: it may, unless
    /// a game says otherwise because it carries the thing itself (food
    /// scooped up in a handful of bits, say). A prop held when it is
    /// marked stays held.
    pub fn set_takeable(&mut self, i: usize, takeable: bool) {
        self.props[i].untakeable = !takeable;
    }

    /// Whether a gravity glove can call prop `i` (`set_callable`).
    pub fn callable(&self, i: usize) -> bool {
        !self.props[i].uncallable
    }

    /// Marks prop `i` as a thing a rope arrow is meant for: one loosed
    /// within `Tuning::rope_assist` of it flies to it.
    pub fn set_rope_target(&mut self, i: usize, on: bool) {
        self.props[i].rope_target = on;
    }

    /// Any arrow loosed within `degrees` of prop `i` flies to it (0, as
    /// every prop starts: none). A game's quiet help for a player who keeps
    /// missing.
    pub fn set_aim_assist(&mut self, i: usize, degrees: f32) {
        self.props[i].assist = degrees.max(0.0);
    }

    /// Takes every rope arrow's line off prop `i` (a game is done with
    /// the haul).
    pub fn unrope(&mut self, i: usize) {
        self.remove_pull_ropes_for_target(i);
    }

    /// Whether a rope arrow's line is on prop `i`.
    pub fn roped(&self, i: usize) -> bool {
        self.rope_on(i)
    }

    /// Puts station `s`'s props back where they started.
    pub fn reset_station(&mut self, s: usize) {
        self.reset_talk();
        // A level of a game's own numbers its stations itself: none of
        // them is the playground's whiteboard, armory or story area.
        let playground = self.playground;
        if (!playground || s == room::WHITEBOARD) && !self.strokes.is_empty() {
            self.strokes.clear();
            self.ink_rev += 1;
        }
        for i in self.props_of(s) {
            self.reset_prop(i);
        }
        if !playground || s == room::ARMORY || s == crate::area::GUN_STATION {
            self.backpack = BACKPACK_START;
            for h in &mut self.hands {
                h.rack = None;
                h.support = None;
                h.steady = None;
            }
        }
        if !playground
            || s == room::ARMORY
            || s == room::ARCHERY
            || s == crate::area::BOW_STATION
            || s == crate::area::GUN_STATION
        {
            for i in self.props_of(s) {
                if self.props[i].spawn.stashed {
                    self.hide(i);
                }
            }
        }
        if !playground || s == room::ARCHERY {
            self.balloons_start();
        }
        if !playground || s == room::HARPOON {
            self.hook = None;
        }
        self.reset_fire(s);
        self.reset_rope(s);
        self.reset_destruct(s);
        self.reset_drones(s);
        if playground && s == crate::area::BOW_STATION {
            self.reset_bow_area();
        }
        if playground && s == crate::area::GUN_STATION {
            self.reset_gun_area();
        }
        self.prev = self.poses();
    }

    /// One fixed step with the controllers at `input`.
    fn step(&mut self, input: &Input) {
        let first = self.steps == 0;
        self.head = input.head;
        let dt = self.tuning.dt();
        self.follow_body(dt, first);
        for h in 0..2 {
            self.read_hand(h, &input.hands[h]);
        }
        self.steady();
        self.before_hands();
        for h in 0..2 {
            self.hand_logic(h);
        }
        self.armory();
        for h in 0..2 {
            self.drive_hand(h, dt);
        }
        self.fly(dt);
        self.float(dt);
        self.follow_head();
        self.crush(dt);
        self.plates(dt);
        self.archery(dt);
        self.harpoon(dt);
        self.step_fire(dt);
        self.age_impacts(dt);
        self.step_rope(dt);
        self.step_destruct(dt);
        self.step_drones(dt);
        self.fixtures(dt);
        self.carry();
        self.step_minigames(dt);
        self.held_pass_hands();
        self.world.step();
        self.steps += 1;
        self.catch();
        self.after_step();
        if self.playground {
            self.step_bow_area(dt);
            self.step_gun_area(dt);
        }
        self.ink();
    }

    fn step_minigames(&mut self, dt: f32) {
        if !self.playground {
            return;
        }
        self.bow_game.tick(dt);
        self.gun_game.tick(dt);
        if self.dialogue.step(dt)
            && let Some(speaker) = self.dialogue.active_speaker()
        {
            self.events.push(Event::DialogueNext { speaker });
        }
        self.characters
            .step(dt, self.head.position, self.dialogue.active_speaker());
        self.touch_guides();
        self.step_talk(dt);
    }

    /// Which world area the player's head is currently in.
    pub fn area_of_head(&self) -> crate::area::AreaId {
        crate::area::area_of(self.head.position)
    }

    /// Views of both friendly NPC guides (`Maren`, `Tinker-7`).
    pub fn character_views(&self) -> [crate::minigame::CharacterView; 2] {
        self.characters.views(self.dialogue.current())
    }

    /// Active dialogue line, if any.
    pub fn dialogue_line(&self) -> Option<&crate::minigame::DialogueLine> {
        self.dialogue.current()
    }

    /// Manually advances dialogue (triggered by A/X when hand is open).
    pub fn advance_dialogue(&mut self) -> bool {
        let advanced = self.dialogue.advance();
        if advanced && let Some(speaker) = self.dialogue.active_speaker() {
            self.events.push(Event::DialogueNext { speaker });
        }
        advanced
    }

    /// Read-only view of a minigame's state, score, and objectives.
    pub fn minigame_view(&self, id: crate::minigame::MinigameId) -> crate::minigame::MinigameView {
        match id {
            crate::minigame::MinigameId::Bow => self.bow_game.view(),
            crate::minigame::MinigameId::Gun => self.gun_game.view(),
        }
    }

    /// Position along a fixture's joint (`None` if not a fixture).
    pub(crate) fn fixture_x(&self, p: usize) -> Option<f32> {
        self.props
            .get(p)
            .and_then(|prop| prop.fixture.as_ref().map(|f| f.x))
    }

    /// Whether a prop is hidden/stashed/collapsed.
    pub(crate) fn is_prop_hidden(&self, p: usize) -> bool {
        self.props.get(p).is_some_and(|prop| prop.stashed)
    }

    /// Sets a prop's padlock lock state.
    pub(crate) fn set_prop_locked(&mut self, p: usize, locked: bool) {
        if let Some(prop) = self.props.get_mut(p) {
            prop.locked = locked;
        }
    }

    /// Sets a fixture's joint position immediately (for scripted resets or triggers).
    pub(crate) fn set_fixture_x(&mut self, p: usize, x: f32) {
        if let Some(prop) = self.props.get_mut(p)
            && let Some(f) = &mut prop.fixture
        {
            let x = x.clamp(f.joint.range.0, f.joint.range.1);
            f.x = x;
            f.latched = f.joint.latch && x.abs() < 0.03;
            let pose = f.pose_at(x);
            self.world.bodies[prop.body].set_position(to_r(pose), true);
        }
    }

    /// Pins a prop as fixed/kinematic in place (e.g. mounted torch, padlock, rope post).
    pub(crate) fn pin_prop(&mut self, p: usize, pose: Pose) {
        if let Some(prop) = self.props.get_mut(p) {
            let b = &mut self.world.bodies[prop.body];
            b.set_body_type(RigidBodyType::KinematicPositionBased, true);
            b.set_position(to_r(pose), true);
        }
    }

    /// The board: markers ink where their tips touch it, the eraser rubs
    /// out what it covers. A level without one takes no ink.
    fn ink(&mut self) {
        let Some(board) = self.board else {
            return;
        };
        let hz = self.tuning.physics_hz;
        for i in 0..self.props.len() {
            let kind = self.props[i].spawn.kind;
            if !matches!(kind, PropKind::Marker | PropKind::Eraser) {
                continue;
            }
            let pose = to_g(self.world.bodies[self.props[i].body].position());
            let holder = self.props[i].held_by;
            if kind == PropKind::Eraser {
                if self.erase(pose) {
                    if let Some(h) = holder {
                        self.hands[h].buzz = self.hands[h].buzz.max(0.15);
                    }
                    if self.events.last() != Some(&Event::Erase { prop: i }) {
                        self.events.push(Event::Erase { prop: i });
                    }
                }
                continue;
            }
            let touch = room::MARKER_RADIUS + INK_GAP;
            let (at, d) = board.local(pose.apply(room::MARKER_TIP));
            // Held, the ink goes where the controller puts the tip, not where
            // the tip has slid to (a marker pressed into the board pivots on
            // its tip, and bounces off it at speed): the line follows the
            // hand, and a controller pushed to or past the face draws.
            let held_tip = holder
                .and_then(|h| self.hands[h].target)
                .zip(kind.grip())
                .map(|(t, grip)| board.local(t.then(grip).apply(room::MARKER_TIP)));
            let touching = d < touch && d > -0.03;
            let (uv, on) = match held_tip {
                Some((uv, dv)) => (uv, (touching || dv < touch) && dv > -0.15),
                None => (at, touching),
            };
            let on = on && board.contains(uv);
            // Coming onto or off the board, the tilted tip slides as it
            // goes: a point is kept only while it moves along the board
            // more than toward or away from it.
            let toward = (d - self.props[i].tip_gap).abs();
            self.props[i].tip_gap = d;
            if !on {
                self.end_stroke(i);
                continue;
            }
            let last = self.props[i]
                .stroke
                .and_then(|s| self.strokes[s].points.last().copied());
            match last {
                Some(l) if (uv - l).length() < INK_JUMP => {
                    let moved = (uv - l).length();
                    if moved >= INK_STEP && moved > 2.0 * toward {
                        let s = &mut self.strokes[self.props[i].stroke.expect("drawing")];
                        s.points.push(uv);
                        s.length += moved;
                        s.top_speed = s.top_speed.max(moved * hz);
                        self.ink_rev += 1;
                        if let Some(h) = holder {
                            let buzz = (0.08 + 0.1 * moved * hz).min(0.3);
                            self.hands[h].buzz = self.hands[h].buzz.max(buzz);
                        }
                    }
                }
                _ => {
                    self.end_stroke(i);
                    self.strokes.push(Stroke {
                        color: self.props[i].spawn.color,
                        points: vec![uv],
                        length: 0.0,
                        top_speed: 0.0,
                    });
                    self.props[i].stroke = Some(self.strokes.len() - 1);
                    self.ink_rev += 1;
                    if let Some(h) = holder {
                        self.hands[h].buzz = self.hands[h].buzz.max(0.25);
                    }
                    self.trim_ink();
                }
            }
        }
    }

    /// Marker `i` comes off the board.
    fn end_stroke(&mut self, i: usize) {
        if let Some(s) = self.props[i].stroke.take() {
            let st = &self.strokes[s];
            self.events.push(Event::Stroke {
                prop: i,
                points: st.points.len(),
                length: st.length,
                top_speed: st.top_speed,
            });
        }
    }

    /// Drops the oldest strokes while there is more ink than `MAX_INK`.
    fn trim_ink(&mut self) {
        let mut total: usize = self.strokes.iter().map(|s| s.points.len()).sum();
        while total > MAX_INK && self.strokes.len() > 1 {
            total -= self.strokes.remove(0).points.len();
            for p in &mut self.props {
                p.stroke = match p.stroke {
                    Some(0) => None,
                    Some(k) => Some(k - 1),
                    None => None,
                };
            }
        }
    }

    /// Rubs out the ink an eraser at `pose` covers, if it is on the board;
    /// whether any went.
    fn erase(&mut self, pose: Pose) -> bool {
        let Some(board) = self.board else {
            return false;
        };
        let h = room::ERASER_HALF;
        let (uv, d) = board.local(pose.position);
        let n = (pose.rotation.inverse() * board.normal).abs();
        let reach = n.dot(h);
        let margin = 0.05;
        if d - reach > 0.006
            || uv.x.abs() > board.half[0] + margin
            || uv.y.abs() > board.half[1] + margin
        {
            return false;
        }
        let inv = pose.rotation.inverse();
        let grow = Vec3::splat(0.004);
        let covered = |p: Vec2| {
            let local = (inv * (board.at(p, 0.0) - pose.position)).abs();
            local.cmple(h + grow + Vec3::Y * 0.006).all()
        };
        if !self
            .strokes
            .iter()
            .any(|s| s.points.iter().any(|&p| covered(p)))
        {
            return false;
        }
        let mut kept = Vec::new();
        for s in self.strokes.drain(..) {
            let mut run: Vec<Vec2> = Vec::new();
            for p in s.points {
                if covered(p) {
                    if !run.is_empty() {
                        kept.push(Stroke {
                            color: s.color,
                            points: std::mem::take(&mut run),
                            length: 0.0,
                            top_speed: 0.0,
                        });
                    }
                } else {
                    run.push(p);
                }
            }
            if !run.is_empty() {
                kept.push(Stroke {
                    color: s.color,
                    points: run,
                    length: 0.0,
                    top_speed: 0.0,
                });
            }
        }
        self.strokes = kept;
        // Strokes were renumbered: a marker on the board starts a new one.
        for p in &mut self.props {
            p.stroke = None;
        }
        self.ink_rev += 1;
        true
    }

    fn read_hand(&mut self, h: usize, input: &HandInput) {
        let (open, close) = (self.tuning.grip_open, self.tuning.grip_close);
        let r = grip_to_hand(h, self.tuning.hand_pitch_deg);
        let hand = &mut self.hands[h];
        hand.target = input
            .pose
            .map(|p| Pose::new(p.position, (p.rotation * r).normalize()));
        match hand.target {
            Some(t) => {
                hand.history.push_back(t);
                while hand.history.len() > 32 {
                    hand.history.pop_front();
                }
            }
            None => hand.history.clear(),
        }
        hand.grip = input.grip;
        hand.trigger = input.trigger;
        hand.button_pressed = input.button && !hand.button;
        hand.button = input.button;
        let was = hand.closed;
        hand.closed = if was {
            input.grip > open
        } else {
            input.grip > close
        };
        hand.pressed = hand.closed && !was;
        hand.opened = !hand.closed && was;
    }

    /// The controller's velocity (linear at `point`, and angular) over the
    /// last `n` steps of hand `h`'s history.
    fn velocity(&self, h: usize, n: usize, point: Vec3) -> (Vec3, Vec3) {
        let hist = &self.hands[h].history;
        if hist.len() < 2 {
            return (Vec3::ZERO, Vec3::ZERO);
        }
        let n = n.clamp(1, hist.len() - 1);
        let (a, b) = (hist[hist.len() - 1 - n], hist[hist.len() - 1]);
        let t = n as f32 * self.tuning.dt();
        let v = (b.position - a.position) / t;
        let w = spin(b.rotation * a.rotation.inverse()) / t;
        (v + w.cross(point - b.position), w)
    }

    /// The prop nearest the palm within reach; a prop in flight counts
    /// from the catch radius.
    fn within_reach(&self, h: usize) -> Option<usize> {
        let palm = self.palm(h);
        let mut best: Option<(usize, f32)> = None;
        for (i, p) in self.props.iter().enumerate() {
            if p.held_by == Some(h)
                || p.stashed
                || p.untakeable
                || p.tucked.is_some()
                || p.locked
                || p.seated.is_some()
                || p.spawn.kind == PropKind::Model(Model::Balloon)
                || matches!(p.arrow, Some(archery::Arrow::Nocked { .. }))
                || (!self.world.bodies[p.body].is_dynamic()
                    && p.fixture.is_none()
                    && p.arrow.is_none()
                    && p.pocket.is_none()
                    && !p.worn)
            {
                continue;
            }
            let zones = match p.spawn.kind {
                PropKind::Model(m) => m.zones(),
                _ => Vec::new(),
            };
            let d = if zones.is_empty() {
                let c = &self.world.colliders[p.collider];
                c.shape().distance_to_point(c.position(), rv(palm), true)
            } else {
                let local = to_g(self.world.bodies[p.body].position())
                    .inverse()
                    .apply(palm);
                zones
                    .iter()
                    .map(|z| z.distance(local).max(0.0))
                    .fold(f32::INFINITY, f32::min)
            };
            let fast = gv(self.world.bodies[p.body].linvel()).length() > 1.5;
            let reach = if p.flight.is_some() || fast {
                self.tuning.catch_radius
            } else {
                self.tuning.grab_radius
            };
            if d <= reach && best.is_none_or(|(_, b)| d < b) {
                best = Some((i, d));
            }
        }
        best.map(|(i, _)| i)
    }

    /// The prop hand `h` points at: nearest the middle of the cone, in
    /// range, and in sight.
    fn find_aim(&self, h: usize) -> Option<usize> {
        let t = self.hands[h].target?;
        let from = t.apply(GRAB_POINT);
        let dir = t.rotation * Vec3::NEG_Z;
        let cone = self.tuning.pull_cone_deg.to_radians();
        let current = self.hands[h].aim;
        let mut best: Option<(usize, f32)> = None;
        for (i, p) in self.props.iter().enumerate() {
            if p.held_by.is_some()
                || p.worn
                || p.flight.is_some()
                || p.fixture.is_some()
                || p.stashed
                || p.seated.is_some()
                || p.pocket.is_some()
                || p.arrow.is_some()
                || !self.world.bodies[p.body].is_dynamic()
                || p.spawn.kind == PropKind::Model(Model::Balloon)
                || p.uncallable
                || p.untakeable
                || p.tucked.is_some()
            {
                continue;
            }
            let at = gv(self.world.bodies[p.body].translation());
            let to = at - from;
            let d = to.length();
            if d < 0.25 || d > self.tuning.pull_range {
                continue;
            }
            let angle = dir.angle_between(to / d);
            // The one aimed at keeps it a little past the cone.
            let limit = if current == Some(i) { 1.5 * cone } else { cone };
            if angle > limit {
                continue;
            }
            let score = angle + 0.005 * d;
            if best.is_some_and(|(_, b)| b <= score) {
                continue;
            }
            // In sight: the first thing on the way is this prop.
            let ray = Ray::new(rv(from), rv(to / d));
            let filter = QueryFilter::new().groups(groups(Group::ALL, Group::ALL ^ G_HAND));
            let seen = match self.world.cast_ray(&ray, d, true, filter) {
                Some((c, _)) => c == p.collider,
                None => true,
            };
            if seen {
                best = Some((i, score));
            }
        }
        best.map(|(i, _)| i)
    }

    fn hand_logic(&mut self, h: usize) {
        if self.hands[h].target.is_none() {
            return;
        }
        let sticky = self.holding(h).is_some_and(|p| self.is_sticky(p));
        if self.hands[h].opened {
            self.hands[h].lock = None;
            if self.hands[h].held.is_some() && !sticky {
                self.release(h, true);
            }
        }
        // A bow hand closing on a rigged line, or on the tail of a rope to
        // haul, puts the bow on the back (it comes back after the ride, or
        // when the hand opens) instead of dropping it.
        if sticky
            && self.hands[h].pressed
            && self.holding(h).is_some_and(|p| self.is(p, Model::Bow))
            && (self.palm_on_rigged_line(h) || self.palm_on_rope_tail(h))
        {
            self.hands[h].pressed = false;
            self.sling_bow(h);
            if self.hands[h].held.is_none() {
                return;
            }
        }
        // A sticky thing goes when the grip is squeezed again and held a
        // moment (a brief squeeze, or one carried over from taking it,
        // keeps it).
        if !sticky || !self.hands[h].closed {
            self.hands[h].letting_go = None;
        } else if self.hands[h].pressed {
            self.hands[h].pressed = false;
            // A squeeze beside a line being hauled is a reach for the
            // line that missed it, not a wish to be rid of the bow.
            self.hands[h].letting_go = (!self.palm_by_a_rope(h)).then_some(0.0);
        } else if let Some(t) = self.hands[h].letting_go {
            let t = t + self.tuning.dt();
            self.hands[h].letting_go = Some(t);
            if t >= self.tuning.release_hold {
                self.hands[h].letting_go = None;
                self.hands[h].buzz = self.hands[h].buzz.max(0.4);
                self.release(h, true);
                return;
            }
        }
        if self.hands[h].held.is_some() {
            let hand = &mut self.hands[h];
            hand.hover = None;
            hand.aim = None;
            return;
        }
        // A rope's tail in the palm comes before what the other hand holds:
        // reaching for the line just loosed, which hangs beside the bow,
        // takes the line and leaves the bow where it is.
        let hover = self
            .within_reach(h)
            .filter(|&p| !(self.props[p].held_by.is_some() && self.palm_on_rope_tail(h)));
        self.hands[h].hover = hover;
        if self.hands[h].pressed {
            if let Some(p) = hover {
                self.grab(h, p, false);
                return;
            }
            if let Some(p) = self.hands[h].aim {
                self.hands[h].lock = Some(p);
            }
        }
        if !self.hands[h].closed {
            self.hands[h].lock = None;
            self.hands[h].aim = if hover.is_none() {
                self.find_aim(h)
            } else {
                None
            };
            return;
        }
        // Closed on a locked prop: a flick launches it.
        if let Some(p) = self.hands[h].lock {
            let prop = &self.props[p];
            if prop.held_by.is_some() || prop.worn || prop.flight.is_some() {
                self.hands[h].lock = None;
                return;
            }
            let t = self.hands[h].target.expect("tracked");
            let (v, w) = self.velocity(h, 3, t.position);
            let at = gv(self.world.bodies[prop.body].translation());
            let back = (t.position - at).normalize_or_zero();
            let wrist = w.dot(t.rotation * Vec3::X);
            if wrist > self.tuning.flick_rate || v.dot(back) > self.tuning.flick_speed {
                self.launch(h, p);
                let hand = &mut self.hands[h];
                hand.lock = None;
                hand.aim = None;
            }
        }
    }

    /// Joins prop `p` to hand `h`. `snap` puts it in the palm (a catch);
    /// otherwise it is held where it is.
    fn grab(&mut self, h: usize, p: usize, snap: bool) {
        if let Some(other) = self.props[p].held_by {
            self.release(other, false);
        }
        let hand_pose = self.hand_pose(h);
        if self.props[p].fixture.is_some() {
            self.grab_fixture(h, p, hand_pose);
            return;
        }
        let prop = &mut self.props[p];
        prop.flight = None;
        prop.crush = 0.0;
        self.arrow_taken(p);
        let prop = &mut self.props[p];
        if prop.pocket.take().is_some() {
            self.world.bodies[prop.body].set_body_type(RigidBodyType::Dynamic, true);
            self.world.colliders[prop.collider].set_collision_groups(prop_groups(true));
        }
        if prop.worn {
            prop.worn = false;
            self.world.bodies[prop.body].set_body_type(RigidBodyType::Dynamic, true);
            self.world.colliders[prop.collider].set_collision_groups(prop_groups(true));
        }
        let body = &mut self.world.bodies[prop.body];
        let model_grip = match prop.spawn.kind {
            PropKind::Model(m) => m.grip(h),
            _ => None,
        };
        if let Some(grip) = prop.spawn.kind.grip().or(model_grip) {
            body.set_position(to_r(hand_pose.then(grip)), true);
        } else if snap {
            let r = prop.spawn.kind.radius();
            let at = hand_pose.apply(GRAB_POINT - Vec3::Y * 0.6 * r);
            body.set_translation(rv(at), true);
        }
        body.set_linvel(Vector::ZERO, true);
        body.set_angvel(Vector::ZERO, true);
        let rel = hand_pose.inverse().then(to_g(body.position()));
        let joint = FixedJointBuilder::new()
            .local_frame1(to_r(rel))
            .local_frame2(RPose::IDENTITY)
            .contacts_enabled(false);
        let prop_body = prop.body;
        prop.held_by = Some(h);
        let joint = self
            .world
            .insert_impulse_joint(self.hands[h].body, prop_body, joint);
        let hand = &mut self.hands[h];
        hand.held = Some(Held {
            prop: p,
            joint: Some(joint),
        });
        hand.hover = None;
        hand.aim = None;
        hand.lock = None;
        hand.buzz = hand.buzz.max(if snap { 0.6 } else { 0.3 });
        self.events.push(Event::Grab { hand: h, prop: p });
    }

    /// Lets go of what hand `h` holds; `throw` gives it the controller's
    /// velocity.
    fn release(&mut self, h: usize, throw: bool) {
        let Some(held) = self.hands[h].held.take() else {
            return;
        };
        if let Some(j) = held.joint {
            self.world.remove_impulse_joint(j);
        }
        let p = held.prop;
        let fixture = self.props[p].fixture.is_some();
        if let Some(f) = &mut self.props[p].fixture {
            f.grasp = None;
        }
        self.props[p].held_by = None;
        self.props[p].crush = 0.0;
        let body = self.props[p].body;
        let centre = gv(self.world.bodies[body].translation());
        let mut speed = 0.0;
        if throw && !fixture {
            let n = (self.tuning.throw_window * self.tuning.physics_hz).round() as usize;
            let (v, w) = self.velocity(h, n, centre);
            let v = v * self.tuning.throw_scale;
            speed = v.length();
            let b = &mut self.world.bodies[body];
            b.set_linvel(rv(v), true);
            b.set_angvel(rv(w), true);
        }
        // The hand is in it: let it out before they collide again.
        let prop = &mut self.props[p];
        prop.hands_off_until = self.steps + (0.15 * self.tuning.physics_hz) as u64;
        self.world.colliders[prop.collider].set_collision_groups(prop_groups(false));
        self.events.push(Event::Release {
            hand: h,
            prop: p,
            speed,
        });
        // A bucket let go upside down over the head is worn.
        if prop.spawn.kind == PropKind::Bucket {
            let pose = to_g(self.world.bodies[body].position());
            let up = pose.rotation * Vec3::Y;
            let on_head = self.head.then(worn_offset()).position;
            if up.y < -0.6 && (pose.position - on_head).length() < 0.25 {
                prop.worn = true;
                self.world.bodies[body].set_body_type(RigidBodyType::KinematicPositionBased, true);
                self.world.colliders[prop.collider].set_collision_groups(InteractionGroups::none());
                self.events.push(Event::Wear { prop: p });
            }
        }
        self.put_away(h, p);
        self.put_in_quiver(h, p);
    }

    /// Launches prop `p` on an arc to hand `h`'s palm.
    fn launch(&mut self, h: usize, p: usize) {
        let to = self.target_palm(h);
        let body = self.props[p].body;
        let from = gv(self.world.bodies[body].translation());
        let d = (to - from).length();
        let t = (self.tuning.pull_time + self.tuning.pull_time_per_m * d).clamp(0.25, 1.5);
        let b = &mut self.world.bodies[body];
        b.set_linvel(rv(arc(from, to, t)), true);
        b.set_angvel(Vector::new(0.0, 1.5, 0.0), true);
        self.props[p].flight = Some(Flight {
            hand: h,
            t: 0.0,
            total: t,
            distance: d,
        });
        self.stats.pulls[PullStats::bucket(d)] += 1;
        self.hands[h].buzz = self.hands[h].buzz.max(0.5);
        self.events.push(Event::Pull {
            hand: h,
            prop: p,
            distance: d,
        });
    }

    /// Where the controller says hand `h`'s palm is (the body's, untracked).
    fn target_palm(&self, h: usize) -> Vec3 {
        match self.hands[h].target {
            Some(t) => t.apply(GRAB_POINT),
            None => self.palm(h),
        }
    }

    /// Props in flight: steered to the palm, given up on after a while.
    fn fly(&mut self, dt: f32) {
        for i in 0..self.props.len() {
            let Some(f) = &mut self.props[i].flight else {
                continue;
            };
            f.t += dt;
            let (hand, left, total, distance) = (f.hand, f.total - f.t, f.total, f.distance);
            if f.t > total + 0.4 {
                self.props[i].flight = None;
                self.events.push(Event::Miss {
                    hand,
                    prop: i,
                    distance,
                });
                continue;
            }
            if self.tuning.pull_homing && left > 0.06 {
                let to = self.target_palm(hand);
                let body = self.props[i].body;
                let from = gv(self.world.bodies[body].translation());
                self.world.bodies[body].set_linvel(rv(arc(from, to, left)), true);
            }
        }
    }

    /// A pulled prop at a closed, empty hand is caught.
    fn catch(&mut self) {
        for i in 0..self.props.len() {
            let Some(f) = &self.props[i].flight else {
                continue;
            };
            let (h, distance) = (f.hand, f.distance);
            let hand = &self.hands[h];
            if !hand.closed || hand.held.is_some() || hand.target.is_none() {
                continue;
            }
            let at = gv(self.world.bodies[self.props[i].body].translation());
            if (at - self.palm(h)).length() <= self.tuning.catch_radius {
                self.grab(h, i, true);
                self.stats.catches[PullStats::bucket(distance)] += 1;
                self.events.push(Event::Catch {
                    hand: h,
                    prop: i,
                    distance,
                });
            }
        }
    }

    /// The orb, let be, drifts back to where it floats, turning slowly.
    fn float(&mut self, dt: f32) {
        for p in &self.props {
            if p.spawn.kind != PropKind::Orb || p.held_by.is_some() || p.flight.is_some() {
                continue;
            }
            let b = &mut self.world.bodies[p.body];
            let at = gv(b.translation());
            let v = gv(b.linvel());
            let v = v * (1.0 - 1.2 * dt) + (room::ORB_HOME - at) * (3.0 * dt);
            let w = gv(b.angvel()).lerp(Vec3::new(0.0, 0.5, 0.0), 0.5 * dt);
            b.set_linvel(rv(v), true);
            b.set_angvel(rv(w), true);
        }
    }

    fn follow_head(&mut self) {
        let on = to_r(self.head.then(worn_offset()));
        for p in &self.props {
            if p.worn {
                self.world.bodies[p.body].set_next_kinematic_position(on);
            }
        }
    }

    fn crush(&mut self, dt: f32) {
        for h in 0..2 {
            let Some(p) = self.holding(h) else { continue };
            if self.props[p].spawn.kind != PropKind::Can || self.props[p].crushed {
                continue;
            }
            if self.hands[h].grip >= self.tuning.crush_grip {
                self.props[p].crush += dt;
                if self.props[p].crush >= self.tuning.crush_time {
                    self.set_crushed(p, true);
                    self.hands[h].buzz = 1.0;
                    self.events.push(Event::Crush { prop: p });
                }
            } else {
                self.props[p].crush = 0.0;
            }
        }
    }

    fn set_crushed(&mut self, p: usize, crushed: bool) {
        let prop = &mut self.props[p];
        prop.crushed = crushed;
        let shape = if crushed {
            SharedShape::cylinder(room::CAN_CRUSHED, room::CAN_RADIUS * 1.15)
        } else {
            SharedShape::cylinder(room::CAN_HALF_HEIGHT, room::CAN_RADIUS)
        };
        self.world.colliders[prop.collider].set_shape(shape);
    }

    /// Drives hand `h`'s body toward its controller.
    /// Takes fixture `p` in hand `h` by its handle: no joint to the hand,
    /// it follows the controller along its own.
    fn grab_fixture(&mut self, h: usize, p: usize, hand_pose: Pose) {
        let Some(t) = self.hands[h].target else {
            return;
        };
        if self.props[p].locked {
            return;
        }
        let body = to_g(self.world.bodies[self.props[p].body].position());
        let at = t.apply(GRAB_POINT);
        let prop = &mut self.props[p];
        let f = prop.fixture.as_mut().expect("a fixture");
        let x = f.x;
        f.latched = false;
        f.grasp = Some(Grasp {
            hand: body.inverse().then(hand_pose),
            goal: x,
            last: f.measure(at).unwrap_or(0.0),
        });
        prop.held_by = Some(h);
        // The hand passes through what it holds.
        self.world.colliders[prop.collider].set_collision_groups(prop_groups(false));
        let hand = &mut self.hands[h];
        hand.held = Some(Held {
            prop: p,
            joint: None,
        });
        hand.hover = None;
        hand.aim = None;
        hand.lock = None;
        hand.buzz = hand.buzz.max(0.3);
        self.events.push(Event::Grab { hand: h, prop: p });
    }

    /// Steers each fixture along its joint: toward where its hand's
    /// controller asks, or, let go, slowing and settling into its detents.
    fn fixtures(&mut self, dt: f32) {
        for i in 0..self.props.len() {
            let Some(f) = &self.props[i].fixture else {
                continue;
            };
            let j = f.joint;
            let body = self.props[i].body;
            let b = &self.world.bodies[body];
            let pose = to_g(b.position());
            // Where it is now, unwound from the last step's.
            let x = match j.motion {
                Motion::Hinge => {
                    let q = pose.rotation * f.zero.rotation.inverse();
                    let twist = 2.0 * Vec3::new(q.x, q.y, q.z).dot(f.axis).atan2(q.w);
                    f.x + wrap(twist - f.x)
                }
                Motion::Slide => (pose.position - f.zero.position).dot(f.axis),
            };
            let mut v = match j.motion {
                Motion::Hinge => gv(b.angvel()).dot(f.axis),
                Motion::Slide => gv(b.linvel()).dot(f.axis),
            };
            let prop_locked = self.props[i].locked;
            let held = self.props[i].held_by;
            let controller = held
                .and_then(|h| self.hands[h].target)
                .map(|t| t.apply(GRAB_POINT));
            let f = self.props[i].fixture.as_mut().expect("a fixture");
            f.x = x;
            let (lo, hi) = j.range;
            let measured = controller.and_then(|at| f.measure(at));
            if let (Some(g), Some(_)) = (&mut f.grasp, controller) {
                if let Some(a) = measured {
                    g.goal += match j.motion {
                        Motion::Hinge => wrap(a - g.last),
                        Motion::Slide => a - g.last,
                    };
                    g.last = a;
                }
                g.goal = g.goal.clamp(lo, hi);
                let top = match j.motion {
                    Motion::Hinge => 14.0,
                    Motion::Slide => 4.0,
                };
                v = (0.6 * (g.goal - x) / dt).clamp(-top, top);
            } else if f.latched || prop_locked {
                v = 0.0;
            } else {
                v *= (1.0 - j.friction * dt).max(0.0);
                for &(at, near) in j.detents {
                    if (x - at).abs() < near {
                        let c = 1.4 * j.snap.sqrt();
                        v += (-(x - at) * j.snap - v * c) * dt;
                    }
                }
            }
            if (x <= lo && v < 0.0) || (x >= hi && v > 0.0) {
                v = 0.0;
            }
            // A door swung shut latches.
            if j.latch && f.grasp.is_none() && !f.latched && x < 0.03 && v <= 0.0 {
                f.latched = true;
                f.settled = None;
                self.events.push(Event::Snap { prop: i, x: 0.0 });
            }
            // Settled into a detent; the ratchet's teeth.
            let settled = j.detents.iter().position(|&(at, _)| (x - at).abs() < 0.02);
            if let Some(k) = settled
                && settled != f.settled
                && f.grasp.is_none()
            {
                self.events.push(Event::Snap {
                    prop: i,
                    x: j.detents[k].0,
                });
            }
            if settled.is_none() || f.grasp.is_none() {
                f.settled = settled;
            }
            if j.click > 0.0 {
                let tooth = (x / j.click).floor() as i32;
                if tooth != f.tooth {
                    f.tooth = tooth;
                    self.events.push(Event::Click { prop: i, x });
                    if let Some(h) = held {
                        self.hands[h].buzz = self.hands[h].buzz.max(0.25);
                    }
                }
            }
            let latched = f.latched || prop_locked;
            let (axis, anchor, zero_pose) = (f.axis, f.anchor, f.pose_at(0.0));
            let shut = f.pose_at(x.clamp(lo, hi));
            let b = &mut self.world.bodies[body];
            if latched {
                b.set_position(to_r(zero_pose), true);
            } else if x < lo - 0.01 || x > hi + 0.01 {
                b.set_position(to_r(shut), true);
            }
            match j.motion {
                Motion::Hinge => {
                    let w = axis * v;
                    let com = gv(b.center_of_mass());
                    b.set_angvel(rv(w), true);
                    b.set_linvel(rv(w.cross(com - anchor)), true);
                }
                Motion::Slide => {
                    b.set_linvel(rv(axis * v), true);
                    b.set_angvel(Vector::ZERO, true);
                }
            }
        }
    }

    fn drive_hand(&mut self, h: usize, dt: f32) {
        let (max_v, max_w) = (self.tuning.hand_max_speed, self.tuning.hand_max_spin);
        let hand = &self.hands[h];
        // On a fixture, the hand stays on its handle; steadying a pistol,
        // on the pistol.
        let on_fixture = hand
            .held
            .as_ref()
            .and_then(|held| {
                let prop = &self.props[held.prop];
                let g = prop.fixture.as_ref()?.grasp.as_ref()?;
                Some(to_g(self.world.bodies[prop.body].position()).then(g.hand))
            })
            .or(hand
                .support
                .map(|s| to_g(self.world.bodies[self.props[s.gun].body].position()).then(s.hand)));
        let body = &mut self.world.bodies[hand.body];
        let Some(t) = hand.target.map(|t| on_fixture.unwrap_or(t)) else {
            body.set_linvel(Vector::ZERO, true);
            body.set_angvel(Vector::ZERO, true);
            return;
        };
        let p = to_g(body.position());
        let v = ((t.position - p.position) / dt).clamp_length_max(max_v);
        let w = (spin(t.rotation * p.rotation.inverse()) / dt).clamp_length_max(max_w);
        body.set_linvel(rv(v), true);
        body.set_angvel(rv(w), true);
    }

    /// A held thing never meets the hands: the other hand coming to it
    /// (to steady a pistol, to rack it, to draw a bow) can't shove it about.
    fn held_pass_hands(&mut self) {
        for h in 0..2 {
            let Some(held) = &self.hands[h].held else {
                continue;
            };
            let p = &self.props[held.prop];
            if p.fixture.is_some() {
                continue;
            }
            let c = &mut self.world.colliders[p.collider];
            if c.collision_groups() != prop_groups(false) {
                c.set_collision_groups(prop_groups(false));
            }
        }
    }

    fn after_step(&mut self) {
        // Props let go of take the hands again.
        for p in &mut self.props {
            if p.hands_off_until != 0
                && self.steps >= p.hands_off_until
                && !p.worn
                && p.held_by.is_none()
                && p.pocket.is_none()
                && p.seated.is_none()
                && !p.stashed
            {
                p.hands_off_until = 0;
                self.world.colliders[p.collider].set_collision_groups(prop_groups(true));
            }
        }
        // Buttons: down past 70 % of the travel presses, up past 30 % lets go.
        for b in 0..self.buttons.len() {
            let depth = self.button_depth(b);
            let travel = room::BUTTON_TRAVEL;
            let btn = &mut self.buttons[b];
            if !btn.pressed && depth > 0.7 * travel {
                btn.pressed = true;
                btn.on = !btn.on;
                let on = btn.on;
                let at = btn.spawn.at;
                self.events.push(Event::Button { button: b, on });
                if self.playground
                    && b >= room::PORTAL_BUTTON_START
                    && b < room::PORTAL_BUTTON_START + crate::area::PORTALS.len()
                {
                    let target_station =
                        crate::area::PORTALS[b - room::PORTAL_BUTTON_START].target_station;
                    self.events.push(Event::Portal { target_station });
                }
                // The hand that pressed it feels the click.
                let near = (0..2).min_by(|&a, &c| {
                    let da = (self.palm(a) - at).length();
                    let dc = (self.palm(c) - at).length();
                    da.total_cmp(&dc)
                });
                if let Some(h) = near {
                    self.hands[h].buzz = self.hands[h].buzz.max(0.7);
                }
            } else if btn.pressed && depth < 0.3 * travel {
                btn.pressed = false;
            }
        }
        for h in 0..2 {
            // A hand meeting something feels it.
            let hand = &self.hands[h];
            let touching = hand.colliders.iter().any(|&c| {
                self.world
                    .narrow_phase
                    .contact_pairs_with(c)
                    .any(|pair| pair.has_any_active_contact())
            });
            let speed = gv(self.world.bodies[hand.body].linvel()).length();
            if touching && !hand.touching && hand.target.is_some() {
                let s = (0.15 + 0.25 * speed).min(0.6);
                let hand = &mut self.hands[h];
                hand.buzz = hand.buzz.max(s);
                self.events.push(Event::Bump { hand: h, speed });
            }
            self.hands[h].touching = touching;
            // Held back too far: give up and jump to the controller.
            if let Some(t) = self.hands[h].target {
                let at = gv(self.world.bodies[self.hands[h].body].translation());
                // Never into the furniture: a controller inside the bench
                // leaves the hand where it is, the ghost showing the gap.
                if (t.position - at).length() > self.tuning.hand_snap && self.hand_fits(t) {
                    // A sticky thing (a bow, a pistol) is never dropped by
                    // accident: it jumps with the hand, as it was held.
                    let carried = self.holding(h).filter(|&p| self.is_sticky(p)).map(|p| {
                        let hand = to_g(self.world.bodies[self.hands[h].body].position());
                        let prop = to_g(self.world.bodies[self.props[p].body].position());
                        (p, hand.inverse().then(prop))
                    });
                    if carried.is_none() {
                        self.release(h, false);
                    }
                    let mut bodies = vec![(self.hands[h].body, t)];
                    if let Some((p, held)) = carried {
                        bodies.push((self.props[p].body, t.then(held)));
                    }
                    for (b, pose) in bodies {
                        let body = &mut self.world.bodies[b];
                        body.set_position(to_r(pose), true);
                        body.set_linvel(Vector::ZERO, true);
                        body.set_angvel(Vector::ZERO, true);
                    }
                }
            }
        }
    }

    /// Whether a hand at `pose` (its own frame) is clear of the fixed pieces.
    fn hand_fits(&self, pose: Pose) -> bool {
        let fist = Cuboid::new(rv(PALM_HALF));
        let at = to_r(pose.then(Pose::at(PALM_CENTER)));
        self.world
            .intersect_shape(at, &fist, QueryFilter::only_fixed())
            .next()
            .is_none()
    }

    /// Every body's pose: the props, the hands, the buttons' caps.
    fn poses(&self) -> Vec<Pose> {
        let b = &self.world.bodies;
        self.props
            .iter()
            .map(|p| p.body)
            .chain(self.hands.iter().map(|h| h.body))
            .chain(self.buttons.iter().map(|x| x.cap))
            .map(|h| to_g(b[h].position()))
            .collect()
    }

    /// Every body's pose as drawn: between the last two steps.
    fn drawn(&self) -> Vec<Pose> {
        let now = self.poses();
        if self.prev.len() != now.len() {
            return now;
        }
        self.prev
            .iter()
            .zip(&now)
            .map(|(a, b)| a.lerp(*b, self.alpha))
            .collect()
    }

    /// The props as drawn.
    pub fn prop_views(&self) -> Vec<PropView> {
        let drawn = self.drawn();
        let head = self.head.then(worn_offset());
        self.props
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let (burning, burn_progress) = self.prop_burning(i);
                PropView {
                    kind: p.spawn.kind,
                    // A worn bucket goes with the head now, not a step behind.
                    pose: if p.worn {
                        head
                    } else {
                        self.carried_pose(&drawn, i)
                            .or_else(|| self.nocked_pose(&drawn, i))
                            .unwrap_or(drawn[i])
                    },
                    color: p.spawn.color,
                    crushed: p.crushed,
                    held: p.held_by,
                    worn: p.worn,
                    hover: self.hands.iter().any(|h| h.hover == Some(i)),
                    aimed: self.hands.iter().any(|h| h.aim == Some(i)),
                    locked: self.hands.iter().any(|h| h.lock == Some(i)),
                    flying: p.flight.is_some(),
                    x: p.fixture
                        .as_ref()
                        .map(|f| f.x)
                        .or(p.gun.as_ref().map(|g| g.slide))
                        .or(self.nocked_on(i).map(|(_, _, draw)| draw)),
                    hidden: p.stashed,
                    rounds: self.rounds_in(i),
                    padlocked: p.locked,
                    burning,
                    burn_progress,
                    is_debris: self.is_debris(i),
                    needs_rack: p.gun.is_some_and(|g| {
                        !g.chambered && g.mag.is_some_and(|m| self.props[m].rounds > 0)
                    }),
                    rack_near: p.gun.is_some()
                        && self.hands.iter().enumerate().any(|(h, hand)| {
                            hand.rack.is_some_and(|r| r.gun == i)
                                || (hand.cue == Some(armory::Cue::Rack)
                                    && self.props[i].held_by == Some(1 - h))
                        }),
                }
            })
            .collect()
    }

    /// The hands as drawn.
    pub fn hand_views(&self) -> [HandView; 2] {
        let drawn = self.drawn();
        let n = self.props.len();
        [LEFT, RIGHT].map(|h| {
            let hand = &self.hands[h];
            let pose = hand.target.map(|_| drawn[n + h]);
            let beam = hand.lock.or(hand.aim);
            HandView {
                pose,
                target: hand.target,
                // A sticky thing is held closed whatever the grip does.
                grip: if self.holding(h).is_some_and(|p| self.is_sticky(p)) {
                    1.0
                } else {
                    hand.grip
                },
                trigger: hand.trigger,
                lag: match (pose, hand.target) {
                    (Some(p), Some(t)) => (p.position - t.position).length(),
                    _ => 0.0,
                },
                beam_to: beam.map(|p| drawn[p].position),
                locked: hand.lock.is_some(),
                holding: hand.held.is_some(),
            }
        })
    }

    /// The buttons as drawn.
    pub fn button_views(&self) -> Vec<ButtonView> {
        let drawn = self.drawn();
        let n = self.props.len() + 2;
        self.buttons
            .iter()
            .enumerate()
            .map(|(i, b)| ButtonView {
                cap: drawn[n + i],
                base: b.spawn.at - Vec3::Y * room::BUTTON_BASE.y,
                lamp: b.spawn.lamp,
                color: b.spawn.color,
                on: b.on,
            })
            .collect()
    }

    /// A fingerprint of every body's pose and velocity, bit for bit.
    pub fn state_hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |x: f32| {
            for b in x.to_bits().to_le_bytes() {
                h ^= b as u64;
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
        };
        let handles = self
            .props
            .iter()
            .map(|p| p.body)
            .chain(self.hands.iter().map(|x| x.body))
            .chain(self.buttons.iter().map(|x| x.cap))
            .chain([self.ground]);
        for hd in handles {
            let b = &self.world.bodies[hd];
            let p = b.position();
            for x in [
                p.translation.x,
                p.translation.y,
                p.translation.z,
                p.rotation.x,
                p.rotation.y,
                p.rotation.z,
                p.rotation.w,
            ] {
                eat(x);
            }
            for v in [b.linvel(), b.angvel()] {
                eat(v.x);
                eat(v.y);
                eat(v.z);
            }
        }
        h
    }
}

/// The rotation `q` as a rotation vector (axis times angle), the short way.
fn spin(q: Quat) -> Vec3 {
    let q = if q.w < 0.0 { -q } else { q };
    let (axis, angle) = q.normalize().to_axis_angle();
    if angle.is_finite() && axis.is_finite() {
        axis * angle
    } else {
        Vec3::ZERO
    }
}

/// The launch velocity that carries a body from `from` to `to` in `t`
/// seconds under gravity.
fn arc(from: Vec3, to: Vec3, t: f32) -> Vec3 {
    (to - from) / t - 0.5 * GRAVITY * t
}

/// A prop's collider, with its mass.
fn prop_collider(kind: PropKind, crushed: bool) -> ColliderBuilder {
    let b = match kind {
        PropKind::Bottle => ColliderBuilder::compound(vec![
            (
                RPose::translation(0.0, -0.03, 0.0),
                SharedShape::cylinder(0.08, room::BOTTLE_RADIUS),
            ),
            (
                RPose::translation(0.0, 0.09, 0.0),
                SharedShape::cylinder(0.04, 0.014),
            ),
        ])
        .mass(0.45),
        PropKind::Can => {
            let hh = if crushed {
                room::CAN_CRUSHED
            } else {
                room::CAN_HALF_HEIGHT
            };
            ColliderBuilder::cylinder(hh, room::CAN_RADIUS).mass(0.35)
        }
        PropKind::Block(h) => ColliderBuilder::cuboid(h.x, h.y, h.z).density(600.0),
        PropKind::Rod { radius, half } => ColliderBuilder::cylinder(half, radius).density(900.0),
        PropKind::Pebble(h) => lump(h, false),
        PropKind::Dome(h) => lump(h, true),
        PropKind::Ball => ColliderBuilder::ball(room::BALL_RADIUS)
            .mass(0.2)
            .restitution(0.6),
        PropKind::Bucket => {
            let (r, hh, w) = (
                room::BUCKET_RADIUS,
                room::BUCKET_HALF_HEIGHT,
                room::BUCKET_WALL,
            );
            let n = room::BUCKET_SIDES;
            let half_side = r * (std::f32::consts::PI / n as f32).tan() + 0.004;
            let mut parts = vec![(
                RPose::translation(0.0, -hh + 0.5 * w, 0.0),
                SharedShape::cylinder(0.5 * w, r),
            )];
            for k in 0..n {
                let a = k as f32 / n as f32 * std::f32::consts::TAU;
                let c = Vector::new(a.cos(), 0.0, a.sin()) * (r - 0.5 * w);
                parts.push((
                    RPose::from_parts(c, Rotation::from_rotation_y(-a)),
                    SharedShape::cuboid(0.5 * w, hh, half_side),
                ));
            }
            ColliderBuilder::compound(parts).mass(0.9)
        }
        PropKind::Lens => {
            let r = room::LENS_RADIUS;
            ColliderBuilder::compound(vec![
                (
                    RPose::IDENTITY,
                    SharedShape::cylinder(room::LENS_HALF_THICK, r),
                ),
                (
                    RPose::IDENTITY,
                    SharedShape::capsule(
                        Vector::new(0.0, 0.0, -r),
                        Vector::new(0.0, 0.0, -r - room::LENS_HANDLE),
                        room::LENS_HANDLE_RADIUS,
                    ),
                ),
            ])
            .mass(0.25)
        }
        PropKind::Orb => ColliderBuilder::ball(room::ORB_RADIUS).mass(0.3),
        PropKind::Marker => ColliderBuilder::capsule_z(room::MARKER_HALF, room::MARKER_RADIUS)
            .mass(0.03)
            .friction(0.1),
        PropKind::Eraser => {
            let h = room::ERASER_HALF;
            ColliderBuilder::cuboid(h.x, h.y, h.z).mass(0.06)
        }
        PropKind::Model(m) => {
            let parts = m
                .parts()
                .into_iter()
                .map(|p| {
                    let shape = match p.prim {
                        Prim::Box(h) => SharedShape::cuboid(h.x, h.y, h.z),
                        Prim::Cylinder { radius, half } => SharedShape::cylinder(half, radius),
                        Prim::Ball(r) => SharedShape::ball(r),
                    };
                    (to_r(p.at), shape)
                })
                .collect();
            ColliderBuilder::compound(parts).mass(m.mass())
        }
    };
    if kind == PropKind::Marker {
        b
    } else if kind.is_morsel() {
        b.friction(1.0)
    } else {
        b.friction(0.7)
    }
}

/// An ellipsoid of half extents `h` (or the half of it over its middle,
/// `dome`) as a convex hull of points on it, as dense as food.
fn lump(h: Vec3, dome: bool) -> ColliderBuilder {
    use std::f32::consts::{FRAC_PI_2, PI, TAU};
    let mut points = Vec::new();
    let rings = 6;
    for r in 0..=rings {
        let t = r as f32 / rings as f32 * if dome { FRAC_PI_2 } else { PI };
        let n = if r == 0 || r == rings && !dome { 1 } else { 10 };
        for s in 0..n {
            let a = s as f32 / n as f32 * TAU;
            let p = Vec3::new(t.sin() * a.cos(), t.cos(), t.sin() * a.sin()) * h;
            points.push(rv(p));
        }
    }
    ColliderBuilder::convex_hull(&points)
        .unwrap_or_else(|| ColliderBuilder::cuboid(h.x, h.y, h.z))
        .density(900.0)
}
