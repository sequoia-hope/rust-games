//! The playground's layout: the fixed pieces, the stations, and where the
//! props and buttons start. One room-scale space: the hand bench ahead, the
//! prop table to the right, the gravity-glove range off to the left, and
//! behind you the passthrough window and, past it, the floating orb.
//!
//! ```text
//!        -Z
//!   [ wall + lamps ]
//!   [ hand bench   ]        1: hand bench
//!                    [p]
//!  shelves  ←  you   [r]    2: prop table (right)
//!  6 4 2 m           [o]    3: glove range (left, shelves 2, 4, 6 m out)
//!   [lens]                  4: passthrough window (behind), the lens
//!   [ wall | window ]            on a stand beside it
//!                    ( o )  5: the floating orb: passthrough all round
//!        +Z
//!
//! Past the prop table, on its own wall facing back toward it, is station
//! 6: the whiteboard, with markers and an eraser on its tray. Behind the
//! hand bench's wall, on a long wall of its own, is station 7: a door, a
//! cabinet of drawers, a lever and a valve wheel.
//! ```

use glam::{Quat, Vec3};

use crate::model::{self, Joint, Model};
use std::f32::consts::{FRAC_PI_2, PI};

/// What a fixed piece is made of, for the renderer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Floor,
    Wood,
    Wall,
    Metal,
    /// A whiteboard's face: smooth and white.
    Board,
    /// A harpoon's anchor plate: a hook bites here and nowhere else.
    Anchor,
    /// A wooden surface or anchor post where rope arrows stick and attach.
    RopeHold,
}

impl Surface {
    /// Whether teleporting may land on it (if level enough and with room
    /// overhead): the floor and the platforms, not tables or shelves.
    pub fn walkable(self) -> bool {
        self == Surface::Floor
    }
}

/// A fixed box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub center: Vec3,
    pub half: Vec3,
    pub surface: Surface,
    /// sRGB.
    pub color: [u8; 3],
    /// Its tilt about its centre (most are level).
    pub turn: Quat,
}

const fn piece(center: [f32; 3], half: [f32; 3], surface: Surface, color: [u8; 3]) -> Piece {
    Piece {
        center: Vec3::from_array(center),
        half: Vec3::from_array(half),
        surface,
        color,
        turn: Quat::IDENTITY,
    }
}

/// A station: where to stand (on the floor) and which way to face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Station {
    pub name: &'static str,
    pub spot: Vec3,
    /// Positive turns right from -Z.
    pub yaw: f32,
}

pub const STATIONS: [Station; 14] = [
    Station {
        name: "hand bench",
        spot: Vec3::new(0.0, 0.0, -0.15),
        yaw: 0.0,
    },
    Station {
        name: "prop table",
        spot: Vec3::new(0.4, 0.0, -0.1),
        yaw: FRAC_PI_2,
    },
    Station {
        name: "gravity-glove range",
        spot: Vec3::new(-0.4, 0.0, -0.1),
        yaw: -FRAC_PI_2,
    },
    Station {
        name: "passthrough window",
        spot: Vec3::new(0.0, 0.0, 0.7),
        yaw: PI,
    },
    Station {
        name: "floating orb",
        spot: Vec3::new(VOID_CENTER.x, 0.0, VOID_CENTER.z - 0.7),
        yaw: PI,
    },
    Station {
        name: "whiteboard",
        spot: Vec3::new(BOARD_FACE_X - 0.6, 0.0, BOARD_CENTER.z),
        yaw: FRAC_PI_2,
    },
    Station {
        name: "door and drawer wall",
        spot: Vec3::new(CABINET_X, 0.0, -1.85),
        yaw: 0.0,
    },
    Station {
        name: "armory",
        spot: Vec3::new(ARMORY_BENCH.x - 0.75, 0.0, ARMORY_BENCH.z),
        yaw: FRAC_PI_2,
    },
    Station {
        name: "target lane",
        spot: LANE_SPOT,
        yaw: FRAC_PI_2,
    },
    Station {
        name: "balloon archery",
        spot: ARCHERY_SPOT,
        yaw: PI,
    },
    Station {
        name: "harpoon tower",
        spot: TOWER_SPOT,
        yaw: PI,
    },
    Station {
        name: "minigame portals",
        spot: crate::area::PORTAL_SPOT,
        yaw: 0.0,
    },
    Station {
        name: "beacon ridge",
        spot: crate::area::BOW_START_SPOT,
        yaw: 0.0,
    },
    Station {
        name: "relay depot",
        spot: crate::area::GUN_START_SPOT,
        yaw: 0.0,
    },
];

/// The harpoon tower: a column with platforms at 3 and 6 m and its top at
/// 10 m, each with a marked anchor plate to hook; you stand before it
/// facing +Z, the harpoon on a stand to your left.
pub const HARPOON: usize = 10;
pub const TOWER_SPOT: Vec3 = Vec3::new(-6.0, 0.0, 3.6);
pub const TOWER: Vec3 = Vec3::new(-6.0, 0.0, 9.0);
pub const TOWER_HALF: f32 = 1.0;
pub const TOWER_TOP: f32 = 10.0;
pub const HARPOON_STAND: Vec3 = Vec3::new(TOWER_SPOT.x + 0.6, BENCH_TOP, TOWER_SPOT.z + 0.2);
pub const ANCHOR_HALF: f32 = 0.3;
/// An anchor plate, and where a hook in it lands you.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    /// The plate's middle, on its face.
    pub plate: Vec3,
    /// Its face's outward normal.
    pub normal: Vec3,
    /// Where you stand once pulled up, on the floor of it.
    pub stand: Vec3,
}
const FACE: f32 = TOWER.z - TOWER_HALF;
pub const ANCHORS: [Anchor; 3] = [
    Anchor {
        plate: Vec3::new(TOWER.x - 0.6, 4.3, FACE - 0.04),
        normal: Vec3::NEG_Z,
        stand: Vec3::new(TOWER.x - 0.6, 3.0, FACE - 0.4),
    },
    Anchor {
        plate: Vec3::new(TOWER.x + 0.8, 7.3, FACE - 0.04),
        normal: Vec3::NEG_Z,
        stand: Vec3::new(TOWER.x + 0.8, 6.0, FACE - 0.4),
    },
    Anchor {
        plate: Vec3::new(TOWER.x - 0.6, TOWER_TOP + 0.8, FACE - 0.04),
        normal: Vec3::NEG_Z,
        stand: Vec3::new(TOWER.x + 0.3, TOWER_TOP, FACE + 0.7),
    },
];
/// A plain wall beside the tower, with no plate: a hook won't hold in it.
pub const BARE_WALL: Vec3 = Vec3::new(-3.3, 2.5, 9.0);

/// Balloon archery: you stand past the window wall facing +Z, out over a
/// field where balloons drift 5 to 30 m away; the bow's rack is on your
/// left.
pub const ARCHERY: usize = 9;
pub const ARCHERY_SPOT: Vec3 = Vec3::new(0.3, 0.0, 5.8);
pub const BOW_RACK: Vec3 = Vec3::new(ARCHERY_SPOT.x + 0.65, BENCH_TOP, ARCHERY_SPOT.z + 0.25);
/// The field's near edge, and how many arrows there are (spares out of
/// sight, in the quiver, until drawn).
pub const FIELD_NEAR: f32 = 12.0;
pub const ARROWS: usize = 12;
/// The balloons' paths: how far out (from the stand), how high, and how
/// fast and which way they drift across, m/s.
pub const BALLOONS: [(f32, f32, f32); 8] = [
    (6.0, 1.8, 0.5),
    (9.0, 2.6, -0.7),
    (12.0, 1.9, 0.9),
    (15.0, 3.4, -0.5),
    (19.0, 2.2, 0.6),
    (23.0, 4.2, -0.8),
    (27.0, 2.8, 0.4),
    (31.0, 5.0, -0.6),
];
/// How far either way of the stand the balloons drift before coming back
/// round, m.
pub const BALLOON_SPAN: f32 = 11.0;

/// The target lane's station: you stand at its counter and shoot down
/// +X at steel plates.
pub const LANE: usize = 8;
pub const LANE_SPOT: Vec3 = Vec3::new(4.95, 0.0, 3.0);
/// The plates' middles: 2.5, 4 and 5.5 m out, at different heights.
pub const PLATES: [Vec3; 4] = [
    Vec3::new(7.45, 1.1, 2.6),
    Vec3::new(8.95, 1.45, 3.3),
    Vec3::new(10.45, 1.0, 2.8),
    Vec3::new(10.45, 1.65, 3.5),
];

/// The armory's station, and its bench's top's middle (facing -X, back
/// toward the whiteboard's wall).
pub const ARMORY: usize = 7;
pub const ARMORY_BENCH: Vec3 = Vec3::new(5.35, BENCH_TOP, 1.0);
pub const ARMORY_BENCH_HALF: Vec3 = Vec3::new(0.3, 0.03, 0.7);

/// The door and drawer wall's station.
pub const DOORS: usize = 6;
/// The wall's face (toward +Z, back toward the hand bench's wall).
pub const DOOR_WALL_FACE: f32 = -2.95;
/// The door's middle across, the cabinet's, the lever's and the valve's.
pub const DOOR_X: f32 = 0.0;
pub const CABINET_X: f32 = 1.3;
pub const LEVER_AT: Vec3 = Vec3::new(2.3, 1.1, DOOR_WALL_FACE + 0.02);
pub const VALVE_AT: Vec3 = Vec3::new(3.0, 1.2, DOOR_WALL_FACE + 0.1);
/// The lamp the lever lights, and the valve's gauge: its glass from the
/// bottom up, which fills as the valve opens.
pub const LEVER_LAMP: Vec3 = Vec3::new(LEVER_AT.x, 1.6, DOOR_WALL_FACE + 0.01);
pub const GAUGE_BOTTOM: Vec3 = Vec3::new(VALVE_AT.x + 0.4, 0.8, DOOR_WALL_FACE + 0.03);
pub const GAUGE_HEIGHT: f32 = 0.8;
pub const GAUGE_HALF_WIDTH: f32 = 0.03;
/// The cabinet's front, its top, and its three drawers' slots.
const CABINET_FRONT: f32 = -2.45;
pub const CABINET_TOP: f32 = 0.95;
const SLOT: f32 = 0.288;
const SLOTS_BOTTOM: f32 = 0.06;

/// The whiteboard's station.
pub const WHITEBOARD: usize = 5;

/// Station 6's whiteboard: its face is the plane x = `BOARD_FACE_X`,
/// facing -X (back toward the room), `BOARD_HALF` wide (along z) and high
/// about `BOARD_CENTER`.
pub const BOARD_FACE_X: f32 = 2.95;
pub const BOARD_CENTER: Vec3 = Vec3::new(BOARD_FACE_X, 1.35, -0.6);
pub const BOARD_HALF: [f32; 2] = [0.7, 0.42];
/// The tray along the board's foot: its top.
pub const TRAY_TOP: f32 = BOARD_CENTER.y - BOARD_HALF[1] - 0.03;

/// A flat surface that takes ink: a rectangle `half` (right, up) about
/// `center`, its face toward `normal`, `right` its first axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Board {
    pub center: Vec3,
    pub half: [f32; 2],
    pub normal: Vec3,
    pub right: Vec3,
}

impl Board {
    pub fn up(&self) -> Vec3 {
        self.normal.cross(self.right)
    }

    /// `p` on the board: (right, up) from the centre, and how far it is in
    /// front of the face.
    pub fn local(&self, p: Vec3) -> (glam::Vec2, f32) {
        let d = p - self.center;
        (
            glam::Vec2::new(d.dot(self.right), d.dot(self.up())),
            d.dot(self.normal),
        )
    }

    /// The point `uv` on the board, `lift` in front of its face.
    pub fn at(&self, uv: glam::Vec2, lift: f32) -> Vec3 {
        self.center + self.right * uv.x + self.up() * uv.y + self.normal * lift
    }

    pub fn contains(&self, uv: glam::Vec2) -> bool {
        uv.x.abs() <= self.half[0] && uv.y.abs() <= self.half[1]
    }
}

/// The whiteboard. Seen from its station (facing +X), right is +Z.
pub const BOARD: Board = Board {
    center: BOARD_CENTER,
    half: BOARD_HALF,
    normal: Vec3::NEG_X,
    right: Vec3::Z,
};

/// The window in station 4's wall: its centre and half width and height.
/// The wall faces -Z (toward the start); the window is a hole onto the
/// real room (passthrough).
pub const WINDOW_CENTER: Vec3 = Vec3::new(0.0, 1.3, WINDOW_WALL_Z);
pub const WINDOW_HALF: [f32; 2] = [0.5, 0.35];
const WINDOW_WALL_Z: f32 = 1.4;

/// The floating orb's place: a circle on the floor, and the orb above its
/// middle. Inside the circle the room fades away to passthrough.
pub const VOID_CENTER: Vec3 = Vec3::new(2.6, 0.0, 2.0);
pub const VOID_RADIUS: f32 = 1.0;
/// How far past the circle's edge the room is all back, m.
pub const VOID_EDGE: f32 = 0.3;
pub const ORB_HOME: Vec3 = Vec3::new(VOID_CENTER.x, 1.25, VOID_CENTER.z);

/// How much of the room is gone with the head at `head`: 1 inside the
/// orb's circle, 0 past its edge, smooth between.
pub fn void_fade(head: Vec3) -> f32 {
    let d = Vec3::new(head.x - VOID_CENTER.x, 0.0, head.z - VOID_CENTER.z).length();
    let t = ((VOID_RADIUS + VOID_EDGE - d) / VOID_EDGE).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A hole onto the real room: a flat rectangle, centre and half extents in
/// its own plane (x, y), facing along `normal`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hole {
    pub center: Vec3,
    pub half: [f32; 2],
    pub normal: Vec3,
}

/// The fixed holes onto the real room: station 4's window.
pub fn holes() -> Vec<Hole> {
    vec![Hole {
        center: WINDOW_CENTER,
        half: WINDOW_HALF,
        normal: Vec3::NEG_Z,
    }]
}

/// The teleport course's platform's middle (on the floor): its top is
/// 0.3 m up. A ramp beside it leans `STEEP_DEG`, past what a landing
/// allows, and a slab beyond it is too low to stand under.
pub const COURSE: Vec3 = Vec3::new(-2.6, 0.0, 2.6);
pub const STEEP_DEG: f32 = 40.0;

/// The hand bench's top, and the prop table's.
pub const BENCH_TOP: f32 = 0.88;
/// The hand bench's wall's face (it stands behind the bench, toward -Z).
pub const WALL_FACE: f32 = -1.2;
/// The shelves of the glove range: their distance from station 3's spot
/// and their top.
pub const SHELVES: [(f32, f32); 3] = [(2.0, 0.9), (4.0, 1.1), (6.0, 1.3)];

const OAK: [u8; 3] = [168, 122, 78];
const DARK_OAK: [u8; 3] = [110, 80, 52];
const STEEL: [u8; 3] = [92, 98, 108];

/// The table legs under a top whose centre is `c` and half extents `h`.
fn legs(c: Vec3, h: Vec3, out: &mut Vec<Piece>) {
    let leg = Vec3::new(0.025, 0.5 * (c.y - h.y), 0.025);
    for sx in [-1.0, 1.0] {
        for sz in [-1.0, 1.0] {
            out.push(Piece {
                center: Vec3::new(c.x + sx * (h.x - 0.04), leg.y, c.z + sz * (h.z - 0.04)),
                half: leg,
                surface: Surface::Metal,
                color: STEEL,
                turn: Quat::IDENTITY,
            });
        }
    }
}

/// A world for the simulation to be built in (`Sim::with_level`): the fixed
/// pieces the hands and props meet, and where the props and buttons start.
/// The playground's own is [`Level::playground`]; a game on this simulation
/// brings its own, in the same vocabulary of surfaces and prop kinds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Level {
    pub pieces: Vec<Piece>,
    pub props: Vec<PropSpawn>,
    pub buttons: Vec<ButtonSpawn>,
    /// The surface a marker's tip inks and an eraser rubs (`Sim::board`,
    /// `Sim::strokes`): anywhere, at any tilt. The level's pieces should
    /// put something solid behind its face (`Surface::Board` is slick).
    /// `None`: nothing takes ink.
    pub board: Option<Board>,
    /// The anchor plates a harpoon's hook holds in (`Event::Hooked`'s
    /// `anchor` is an index into these). The level's pieces should put a
    /// plate where each one is ([`Surface::Anchor`], [`ANCHOR_HALF`]
    /// square).
    pub anchors: Vec<Anchor>,
}

impl Level {
    /// The playground: the hub room and both story areas.
    pub fn playground() -> Level {
        let mut level = Level {
            pieces: pieces(),
            props: props(),
            buttons: buttons(),
            board: Some(BOARD),
            anchors: ANCHORS.to_vec(),
        };
        level.pieces.extend(bow_pieces());
        level.pieces.extend(gun_pieces());
        level.props.extend(minigame_props());
        level.buttons.extend(minigame_buttons());
        level
    }
}

/// Every fixed piece.
pub fn pieces() -> Vec<Piece> {
    let mut out = vec![
        // The floor, its top at 0.
        piece(
            [0.0, -0.05, 0.0],
            [12.0, 0.05, 12.0],
            Surface::Floor,
            [150, 150, 146],
        ),
        // The hand bench's wall, with a ledge to rest a hand on.
        piece(
            [0.0, 1.2, WALL_FACE - 0.05],
            [1.2, 1.2, 0.05],
            Surface::Wall,
            [196, 190, 178],
        ),
        piece(
            [0.0, 1.12, WALL_FACE + 0.04],
            [0.9, 0.02, 0.04],
            Surface::Wood,
            DARK_OAK,
        ),
        // The glove range's backstop, past the last shelf.
        piece(
            [-7.6, 1.5, -0.1],
            [0.1, 1.5, 3.0],
            Surface::Wall,
            [176, 182, 190],
        ),
    ];
    // The hand bench: its top's front edge half a metre ahead of the spot.
    let bench = (
        Vec3::new(0.0, BENCH_TOP - 0.03, -0.8),
        Vec3::new(0.6, 0.03, 0.3),
    );
    // The prop table, its long side toward station 2.
    let table = (
        Vec3::new(1.05, BENCH_TOP - 0.03, -0.1),
        Vec3::new(0.3, 0.03, 0.6),
    );
    for (c, h) in [bench, table] {
        out.push(Piece {
            center: c,
            half: h,
            surface: Surface::Wood,
            color: OAK,
            turn: Quat::IDENTITY,
        });
        legs(c, h, &mut out);
    }
    // Station 4: a wall behind the start with a window in it (four pieces
    // round the hole), a frame round the window, and a stand for the lens.
    let (wc, [hw, hh]) = (WINDOW_CENTER, WINDOW_HALF);
    let (wz, t) = (WINDOW_WALL_Z, 0.05);
    let (half_w, top) = (1.2, 2.4);
    let wall = [196, 190, 178];
    out.push(piece(
        [-(half_w + hw) / 2.0, top / 2.0, wz],
        [(half_w - hw) / 2.0, top / 2.0, t],
        Surface::Wall,
        wall,
    ));
    out.push(piece(
        [(half_w + hw) / 2.0, top / 2.0, wz],
        [(half_w - hw) / 2.0, top / 2.0, t],
        Surface::Wall,
        wall,
    ));
    out.push(piece(
        [0.0, (wc.y - hh) / 2.0, wz],
        [hw, (wc.y - hh) / 2.0, t],
        Surface::Wall,
        wall,
    ));
    out.push(piece(
        [0.0, (top + wc.y + hh) / 2.0, wz],
        [hw, (top - wc.y - hh) / 2.0, t],
        Surface::Wall,
        wall,
    ));
    let f = 0.03;
    for (c, h) in [
        ([wc.x, wc.y - hh - f, wz - t], [hw + 2.0 * f, f, 0.03]),
        ([wc.x, wc.y + hh + f, wz - t], [hw + 2.0 * f, f, 0.03]),
        ([wc.x - hw - f, wc.y, wz - t], [f, hh, 0.03]),
        ([wc.x + hw + f, wc.y, wz - t], [f, hh, 0.03]),
    ] {
        out.push(piece(c, h, Surface::Wood, DARK_OAK));
    }
    let stand = (
        Vec3::new(-0.75, BENCH_TOP - 0.03, 0.85),
        Vec3::new(0.22, 0.03, 0.22),
    );
    out.push(Piece {
        center: stand.0,
        half: stand.1,
        surface: Surface::Wood,
        color: OAK,
        turn: Quat::IDENTITY,
    });
    legs(stand.0, stand.1, &mut out);
    // Station 6: the whiteboard on a wall of its own, a tray at its foot
    // with a lip so a marker can't roll off.
    let (c, [hw, hh]) = (BOARD_CENTER, BOARD_HALF);
    out.push(piece(
        [BOARD_FACE_X + 0.07, 1.2, c.z],
        [0.05, 1.2, hw + 0.3],
        Surface::Wall,
        [176, 182, 190],
    ));
    out.push(piece(
        [BOARD_FACE_X + 0.01, c.y, c.z],
        [0.01, hh, hw],
        Surface::Board,
        [242, 242, 238],
    ));
    for (y, h) in [(c.y - hh - 0.01, 0.01), (c.y + hh + 0.01, 0.01)] {
        out.push(piece(
            [BOARD_FACE_X - 0.005, y, c.z],
            [0.015, h, hw + 0.02],
            Surface::Metal,
            [170, 174, 180],
        ));
    }
    for z in [c.z - hw - 0.01, c.z + hw + 0.01] {
        out.push(piece(
            [BOARD_FACE_X - 0.005, c.y, z],
            [0.015, hh + 0.02, 0.01],
            Surface::Metal,
            [170, 174, 180],
        ));
    }
    out.push(piece(
        [BOARD_FACE_X - 0.05, TRAY_TOP - 0.01, c.z],
        [0.05, 0.01, 0.5],
        Surface::Metal,
        [170, 174, 180],
    ));
    out.push(piece(
        [BOARD_FACE_X - 0.097, TRAY_TOP + 0.008, c.z],
        [0.003, 0.008, 0.5],
        Surface::Metal,
        [170, 174, 180],
    ));
    // The teleport course, past the lens stand: a platform to land on, a
    // ramp too steep to, and a slab too low to stand under.
    let (px, pz) = (COURSE.x, COURSE.z);
    out.push(piece(
        [px, 0.15, pz],
        [0.6, 0.15, 0.6],
        Surface::Floor,
        [128, 140, 150],
    ));
    out.push(Piece {
        center: Vec3::new(px - 1.6, 0.45, pz),
        half: Vec3::new(0.6, 0.04, 0.5),
        surface: Surface::Floor,
        color: [150, 128, 118],
        turn: Quat::from_rotation_z(-STEEP_DEG.to_radians()),
    });
    out.push(piece(
        [px, 1.25, pz + 1.7],
        [0.7, 0.05, 0.5],
        Surface::Wall,
        [176, 182, 190],
    ));
    for x in [-0.65, 0.65] {
        for z in [-0.45, 0.45] {
            out.push(piece(
                [px + x, 0.6, pz + 1.7 + z],
                [0.03, 0.6, 0.03],
                Surface::Metal,
                STEEL,
            ));
        }
    }
    // Station 5 has no fixed pieces: the renderer draws its ring on the
    // floor (`VOID_CENTER`, `VOID_RADIUS`).
    // The shelves: a plank each on two posts.
    let s3 = STATIONS[2].spot;
    for (d, top) in SHELVES {
        let x = s3.x - d;
        out.push(piece(
            [x, top - 0.02, s3.z],
            [0.2, 0.02, 0.6],
            Surface::Wood,
            OAK,
        ));
        for z in [-0.55, 0.55] {
            out.push(piece(
                [x, 0.5 * (top - 0.04), s3.z + z],
                [0.03, 0.5 * (top - 0.04), 0.03],
                Surface::Metal,
                STEEL,
            ));
        }
    }
    door_wall(&mut out);
    let c = ARMORY_BENCH - Vec3::Y * ARMORY_BENCH_HALF.y;
    out.push(piece(
        c.to_array(),
        ARMORY_BENCH_HALF.to_array(),
        Surface::Wood,
        DARK_OAK,
    ));
    legs(c, ARMORY_BENCH_HALF, &mut out);
    // The lane: a counter to lean on, a stand under each plate, a
    // backstop.
    let top = Vec3::new(LANE_SPOT.x + 0.5, 1.0, LANE_SPOT.z);
    let half = Vec3::new(0.15, 0.03, 0.6);
    out.push(piece(
        (top - Vec3::Y * half.y).to_array(),
        half.to_array(),
        Surface::Wood,
        OAK,
    ));
    legs(top - Vec3::Y * half.y, half, &mut out);
    for p in PLATES {
        let foot = p.y - model::PLATE_ARM - 0.025;
        out.push(piece(
            [p.x + 0.01, 0.5 * foot, p.z],
            [0.03, 0.5 * foot, 0.03],
            Surface::Metal,
            STEEL,
        ));
    }
    out.push(piece(
        [11.7, 1.25, 3.0],
        [0.1, 1.25, 1.6],
        Surface::Wall,
        [120, 96, 74],
    ));
    // The harpoon tower.
    let t = TOWER;
    let rock = [128, 124, 118];
    let deck = [150, 120, 84];
    let column = TOWER_TOP - 0.1;
    out.push(piece(
        [t.x, column / 2.0, t.z],
        [TOWER_HALF, column / 2.0, TOWER_HALF],
        Surface::Wall,
        rock,
    ));
    // The top is a floor: a thin deck over the column.
    out.push(piece(
        [t.x, TOWER_TOP - 0.05, t.z],
        [TOWER_HALF + 0.02, 0.05, TOWER_HALF + 0.02],
        Surface::Floor,
        deck,
    ));
    for a in &ANCHORS[..2] {
        let c = Vec3::new(a.stand.x, a.stand.y - 0.1, FACE - 0.4);
        out.push(piece(c.to_array(), [0.6, 0.1, 0.4], Surface::Floor, deck));
    }
    // The top's plate stands on a post at its edge.
    let top = ANCHORS[2].plate;
    out.push(piece(
        [top.x, TOWER_TOP + 0.6, FACE + 0.06],
        [0.35, 0.6, 0.06],
        Surface::Wall,
        rock,
    ));
    for a in ANCHORS {
        out.push(piece(
            (a.plate - a.normal * 0.02).to_array(),
            [ANCHOR_HALF, ANCHOR_HALF, 0.02],
            Surface::Anchor,
            [250, 170, 30],
        ));
    }
    out.push(piece(
        BARE_WALL.to_array(),
        [1.0, 2.5, 0.1],
        Surface::Wall,
        rock,
    ));
    let stand = HARPOON_STAND - Vec3::Y * 0.03;
    let stand_half = Vec3::new(0.2, 0.03, 0.35);
    out.push(piece(
        stand.to_array(),
        stand_half.to_array(),
        Surface::Wood,
        OAK,
    ));
    legs(stand, stand_half, &mut out);
    // Archery: the bow's rack, and the field beyond the room's floor.
    let rack = BOW_RACK - Vec3::Y * 0.03;
    let rack_half = Vec3::new(0.2, 0.03, 0.7);
    out.push(piece(
        rack.to_array(),
        rack_half.to_array(),
        Surface::Wood,
        OAK,
    ));
    legs(rack, rack_half, &mut out);
    out.push(piece(
        [0.0, -0.05, FIELD_NEAR + 15.0],
        [16.0, 0.05, 15.0],
        Surface::Floor,
        [112, 150, 92],
    ));
    // Hub portal alcove (Station 12): two portal arch frames aligned with
    // `PortalArch` outer columns (`±0.98`, lintel `2.52`) so glow strips show cleanly.
    for portal in crate::area::PORTALS {
        let a = portal.arch;
        for sx in [-0.98f32, 0.98] {
            out.push(piece(
                [a.x + sx, 1.15, a.z],
                [0.14, 1.15, 0.16],
                Surface::Wall,
                [96, 104, 118],
            ));
        }
        out.push(piece(
            [a.x, 2.52, a.z],
            [1.12, 0.14, 0.16],
            Surface::Wall,
            [96, 104, 118],
        ));
        let b = portal.button;
        out.push(piece(
            [b.x, 0.5 * b.y, b.z],
            [0.18, 0.5 * b.y, 0.18],
            Surface::Wood,
            DARK_OAK,
        ));
    }
    out
}

/// Fixed physics pieces in Beacon Ridge.
pub fn bow_pieces() -> Vec<Piece> {
    crate::bow_area::pieces()
}

/// Fixed physics pieces in Relay Depot.
pub fn gun_pieces() -> Vec<Piece> {
    crate::gun_area::pieces()
}

/// Props in Beacon Ridge and Relay Depot.
pub fn minigame_props() -> Vec<PropSpawn> {
    let mut out = crate::bow_area::props();
    out.extend(crate::gun_area::props());
    out
}

/// Buttons in Beacon Ridge and Relay Depot.
pub fn minigame_buttons() -> Vec<ButtonSpawn> {
    let mut out = crate::bow_area::buttons();
    out.extend(crate::gun_area::buttons());
    out
}

/// Station 7's wall: a doorway, the cabinet against the wall, the lever's
/// plate, the valve's stem and the gauge's back.
fn door_wall(out: &mut Vec<Piece>) {
    let f = DOOR_WALL_FACE;
    let wall = |x0: f32, x1: f32, y0: f32, y1: f32| {
        piece(
            [0.5 * (x0 + x1), 0.5 * (y0 + y1), f - 0.05],
            [0.5 * (x1 - x0), 0.5 * (y1 - y0), 0.05],
            Surface::Wall,
            [196, 190, 178],
        )
    };
    let gap = model::DOOR_HALF.x + 0.02;
    let top = 2.0 * model::DOOR_HALF.y + 0.06;
    out.push(wall(-1.8, DOOR_X - gap, 0.0, 2.4));
    out.push(wall(DOOR_X + gap, 3.6, 0.0, 2.4));
    out.push(wall(DOOR_X - gap, DOOR_X + gap, top, 2.4));
    // The frame: jambs and a head, proud of the wall both sides.
    for x in [DOOR_X - gap - 0.03, DOOR_X + gap + 0.03] {
        out.push(piece(
            [x, 0.5 * top, f - 0.05],
            [0.03, 0.5 * top, 0.07],
            Surface::Wood,
            OAK,
        ));
    }
    out.push(piece(
        [DOOR_X, top + 0.03, f - 0.05],
        [gap + 0.06, 0.03, 0.07],
        Surface::Wood,
        OAK,
    ));
    // The cabinet: sides, top, back, a floor and the shelves between the
    // drawers.
    let (cx, back) = (CABINET_X, f);
    let (hw, depth) = (0.3, CABINET_FRONT - back);
    let zc = back + 0.5 * depth;
    for sx in [-1.0, 1.0] {
        out.push(piece(
            [cx + sx * (hw - 0.0125), 0.5 * CABINET_TOP, zc],
            [0.0125, 0.5 * CABINET_TOP, 0.5 * depth],
            Surface::Wood,
            DARK_OAK,
        ));
    }
    out.push(piece(
        [cx, CABINET_TOP - 0.0125, zc + 0.01],
        [hw, 0.0125, 0.5 * depth + 0.01],
        Surface::Wood,
        DARK_OAK,
    ));
    out.push(piece(
        [cx, 0.5 * CABINET_TOP, back + 0.0075],
        [hw - 0.025, 0.5 * CABINET_TOP, 0.0075],
        Surface::Wood,
        DARK_OAK,
    ));
    for k in 0..3 {
        let y = SLOTS_BOTTOM + SLOT * k as f32;
        out.push(piece(
            [cx, y - 0.006, zc],
            [hw - 0.025, 0.006, 0.5 * depth],
            Surface::Wood,
            DARK_OAK,
        ));
    }
    // The lever's plate, the valve's stem, the gauge's back.
    out.push(piece(
        [LEVER_AT.x, LEVER_AT.y, f + 0.01],
        [0.06, 0.09, 0.01],
        Surface::Metal,
        STEEL,
    ));
    out.push(piece(
        [VALVE_AT.x, VALVE_AT.y, 0.5 * (f + VALVE_AT.z - 0.03)],
        [0.02, 0.02, 0.5 * (VALVE_AT.z - 0.03 - f)],
        Surface::Metal,
        STEEL,
    ));
    let g = GAUGE_BOTTOM;
    out.push(piece(
        [g.x, g.y + 0.5 * GAUGE_HEIGHT, f + 0.01],
        [GAUGE_HALF_WIDTH + 0.02, 0.5 * GAUGE_HEIGHT + 0.02, 0.01],
        Surface::Metal,
        [40, 44, 52],
    ));
}

/// The middle of drawer `k` of the cabinet (0 the bottom) when shut.
pub fn drawer_at(k: usize) -> Vec3 {
    let y = SLOTS_BOTTOM + SLOT * (k as f32 + 0.5);
    let z = CABINET_FRONT + 0.02 - 2.0 * model::DRAWER_FRONT.z - model::DRAWER_HALF.z;
    Vec3::new(CABINET_X, y, z)
}

/// What a prop is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PropKind {
    /// A glass bottle, its neck up (+Y).
    Bottle,
    /// A soda can: crush it in a hand.
    Can,
    /// A wooden block of these half extents.
    Block(Vec3),
    Ball,
    /// A bucket, open at +Y: wear it.
    Bucket,
    /// A hand lens: a disc (flat, its faces up and down) on a handle along
    /// -Z. Its faces are holes onto the real room.
    Lens,
    /// The floating orb: no weight, drifting back to where it floats.
    Orb,
    /// A whiteboard marker: a stick along Z, its tip at -Z; held in a
    /// pencil grip. Its colour is its ink's.
    Marker,
    /// A whiteboard eraser: a block, its felt face down (-Y).
    Eraser,
    /// Made of simple parts (`model`), perhaps on a joint.
    Model(Model),
    /// A small cylinder about its Y, of this radius and half length: a
    /// round of carrot, a stick of one.
    Rod {
        radius: f32,
        half: f32,
    },
    /// A rounded lump, an ellipsoid of these half extents: a chickpea, a
    /// pebble.
    Pebble(Vec3),
    /// Half an ellipsoid of these half extents, its flat face down (-Y)
    /// and its origin in that face's middle: a potato cut in half.
    Dome(Vec3),
}

impl PropKind {
    /// From its centre down to what it stands on, upright.
    pub fn rest_height(self) -> f32 {
        match self {
            PropKind::Bottle => BOTTLE_BOTTOM,
            PropKind::Can => CAN_HALF_HEIGHT,
            PropKind::Block(h) => h.y,
            PropKind::Ball => BALL_RADIUS,
            PropKind::Bucket => BUCKET_HALF_HEIGHT,
            PropKind::Lens => LENS_HANDLE_RADIUS,
            PropKind::Orb => ORB_RADIUS,
            PropKind::Marker => MARKER_RADIUS,
            PropKind::Eraser => ERASER_HALF.y,
            PropKind::Model(m) => m.rest_height(),
            PropKind::Rod { radius, .. } => radius,
            PropKind::Pebble(h) => h.y,
            PropKind::Dome(_) => 0.0,
        }
    }

    /// The joint that ties it to the room, if it is tied.
    pub fn joint(self) -> Option<Joint> {
        match self {
            PropKind::Model(m) => m.joint(),
            _ => None,
        }
    }

    /// Where a hand holds it, if it has a grip of its own: its pose in the
    /// hand's frame (palm down, fingers -Z). Grabbed anywhere, it snaps
    /// there; props without one are held where they were touched.
    pub fn grip(self) -> Option<crate::Pose> {
        match self {
            // A pencil grip: the tip ahead of the fist and a little down,
            // well past the fingertips so it, not the fingers, meets the
            // board; its back end in the fist.
            PropKind::Marker => {
                let tilt = glam::Quat::from_rotation_x(-MARKER_TILT_DEG.to_radians());
                let ahead = tilt * Vec3::NEG_Z;
                Some(crate::Pose::new(
                    crate::GRAB_POINT + Vec3::Y * 0.012 + ahead * 0.08,
                    tilt,
                ))
            }
            _ => None,
        }
    }

    /// About how far its surface is from its centre, for placing it in a
    /// hand that catches it.
    pub fn radius(self) -> f32 {
        match self {
            PropKind::Bottle => BOTTLE_RADIUS,
            PropKind::Can => CAN_RADIUS,
            PropKind::Block(h) => h.min_element(),
            PropKind::Ball => BALL_RADIUS,
            PropKind::Bucket => BUCKET_RADIUS,
            PropKind::Lens => LENS_HANDLE_RADIUS,
            PropKind::Orb => ORB_RADIUS,
            PropKind::Marker => MARKER_RADIUS,
            PropKind::Eraser => ERASER_HALF.y,
            PropKind::Model(m) => m.radius(),
            PropKind::Rod { radius, half } => radius.min(half),
            PropKind::Pebble(h) => h.min_element(),
            PropKind::Dome(h) => 0.5 * h.y,
        }
    }

    /// A rod, pebble or dome: a small thing, like food, that grips and
    /// rolls little.
    pub fn is_morsel(self) -> bool {
        matches!(
            self,
            PropKind::Rod { .. } | PropKind::Pebble(_) | PropKind::Dome(_)
        )
    }

    pub fn name(self) -> &'static str {
        match self {
            PropKind::Bottle => "bottle",
            PropKind::Can => "can",
            PropKind::Block(_) => "block",
            PropKind::Ball => "ball",
            PropKind::Bucket => "bucket",
            PropKind::Lens => "lens",
            PropKind::Orb => "orb",
            PropKind::Marker => "marker",
            PropKind::Eraser => "eraser",
            PropKind::Model(m) => m.name(),
            PropKind::Rod { .. } => "rod",
            PropKind::Pebble(_) => "pebble",
            PropKind::Dome(_) => "dome",
        }
    }
}

pub const BOTTLE_RADIUS: f32 = 0.036;
/// The bottle's body from its centre down, and its neck's top above.
pub const BOTTLE_BOTTOM: f32 = 0.11;
pub const BOTTLE_TOP: f32 = 0.13;
pub const CAN_RADIUS: f32 = 0.033;
pub const CAN_HALF_HEIGHT: f32 = 0.06;
/// A crushed can's half height.
pub const CAN_CRUSHED: f32 = 0.022;
pub const BALL_RADIUS: f32 = 0.05;
pub const BUCKET_RADIUS: f32 = 0.12;
pub const BUCKET_HALF_HEIGHT: f32 = 0.13;
/// Its wall's thickness, and how many flat pieces make it round.
pub const BUCKET_WALL: f32 = 0.012;
pub const BUCKET_SIDES: usize = 10;
/// The lens: its disc's radius and half thickness, and its handle's
/// radius, and how far the handle reaches past the rim.
pub const LENS_RADIUS: f32 = 0.075;
pub const LENS_HALF_THICK: f32 = 0.008;
pub const LENS_HANDLE_RADIUS: f32 = 0.011;
pub const LENS_HANDLE: f32 = 0.11;
pub const ORB_RADIUS: f32 = 0.09;
/// The marker: its body's radius and half length (a capsule's segment),
/// and how far below the hand's pointing it is held, degrees.
pub const MARKER_RADIUS: f32 = 0.009;
pub const MARKER_HALF: f32 = 0.06;
pub const MARKER_TILT_DEG: f32 = 25.0;
/// The tip's centre, in the marker's frame: the capsule's end.
pub const MARKER_TIP: Vec3 = Vec3::new(0.0, 0.0, -MARKER_HALF);
/// The eraser's half extents.
pub const ERASER_HALF: Vec3 = Vec3::new(0.03, 0.02, 0.065);
/// The ink: how wide a stroke is, m.
pub const INK_WIDTH: f32 = 0.005;

/// A prop where it starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PropSpawn {
    pub kind: PropKind,
    pub at: Vec3,
    pub yaw: f32,
    /// A turn of its own before the yaw (most have none).
    pub turn: Quat,
    /// Starts in the backpack, out of sight (spare magazines).
    pub stashed: bool,
    /// The station it belongs to, for putting it back.
    pub station: usize,
    pub color: [u8; 3],
}

impl PropSpawn {
    /// Where it starts: on a joint, the joint's zero.
    pub fn pose(&self) -> crate::Pose {
        crate::Pose::new(self.at, Quat::from_rotation_y(-self.yaw) * self.turn)
    }
}

/// Every prop, where it starts.
pub fn props() -> Vec<PropSpawn> {
    let mut out = Vec::new();
    let mut put = |kind: PropKind, x: f32, top: f32, z: f32, yaw: f32, station: usize, color| {
        out.push(PropSpawn {
            kind,
            at: Vec3::new(x, top + kind.rest_height() + 0.002, z),
            yaw,
            turn: Quat::IDENTITY,
            stashed: false,
            station,
            color,
        });
    };
    let small = PropKind::Block(Vec3::splat(0.035));
    let long = PropKind::Block(Vec3::new(0.03, 0.03, 0.09));
    let big = PropKind::Block(Vec3::splat(0.05));
    // Station 1: a few blocks on the bench to push about.
    put(small, -0.45, BENCH_TOP, -0.62, 0.3, 0, [214, 92, 60]);
    put(long, 0.45, BENCH_TOP, -0.65, -0.4, 0, [70, 130, 200]);
    // Station 2: the prop table (x from 0.75 near to 1.35 far).
    let t = BENCH_TOP;
    put(PropKind::Bottle, 0.92, t, -0.55, 0.0, 1, [60, 120, 70]);
    put(PropKind::Bottle, 1.1, t, -0.42, 0.0, 1, [120, 80, 40]);
    put(PropKind::Can, 0.9, t, -0.2, 0.0, 1, [200, 40, 40]);
    put(PropKind::Can, 0.9, t, -0.05, 0.0, 1, [40, 120, 210]);
    put(PropKind::Can, 1.05, t, -0.12, 0.0, 1, [230, 190, 40]);
    put(PropKind::Bucket, 1.1, t, 0.3, 0.0, 1, [200, 200, 205]);
    put(small, 0.9, t, 0.15, 0.2, 1, [214, 92, 60]);
    put(big, 1.2, t, 0.05, 0.5, 1, [90, 170, 90]);
    put(long, 0.88, t, 0.38, 1.2, 1, [70, 130, 200]);
    // Station 4: the lens on its stand (station 5's orb is last).
    put(PropKind::Lens, -0.75, BENCH_TOP, 0.82, 0.0, 3, [40, 40, 46]);
    // Station 3: three props a shelf.
    let s3 = STATIONS[2].spot;
    let kinds = [
        [PropKind::Can, small, PropKind::Ball],
        [PropKind::Ball, PropKind::Can, small],
        [small, PropKind::Ball, PropKind::Can],
    ];
    let colors = [[220, 120, 40], [80, 160, 220], [230, 210, 60]];
    for (row, (d, top)) in SHELVES.iter().enumerate() {
        for (k, z) in [-0.35f32, 0.0, 0.35].into_iter().enumerate() {
            put(kinds[row][k], s3.x - d, *top, s3.z + z, 0.0, 2, colors[k]);
        }
    }
    // Station 6: three markers and the eraser on the tray.
    let tx = BOARD_FACE_X - 0.05;
    for (z, color) in [
        (-0.35, [30, 30, 34]),
        (-0.25, [200, 40, 40]),
        (-0.15, [40, 90, 200]),
    ] {
        put(
            PropKind::Marker,
            tx,
            TRAY_TOP,
            BOARD_CENTER.z + z,
            0.0,
            WHITEBOARD,
            color,
        );
    }
    put(
        PropKind::Eraser,
        tx,
        TRAY_TOP,
        BOARD_CENTER.z + 0.25,
        0.0,
        WHITEBOARD,
        [70, 70, 76],
    );
    // Station 5: the orb, in the air.
    out.push(PropSpawn {
        kind: PropKind::Orb,
        at: ORB_HOME,
        yaw: 0.0,
        turn: Quat::IDENTITY,
        stashed: false,
        station: 4,
        color: [120, 200, 255],
    });
    // Station 7: the door, three drawers, the lever (its arm out from the
    // wall at its zero) and the valve wheel.
    let fixture = |m: Model, at: Vec3, turn: Quat, color: [u8; 3]| PropSpawn {
        kind: PropKind::Model(m),
        at,
        yaw: 0.0,
        turn,
        stashed: false,
        station: DOORS,
        color,
    };
    out.push(fixture(
        Model::Door,
        Vec3::new(
            DOOR_X,
            model::DOOR_HALF.y + 0.02,
            DOOR_WALL_FACE - model::DOOR_HALF.z,
        ),
        Quat::IDENTITY,
        [150, 104, 70],
    ));
    for k in 0..3 {
        out.push(fixture(
            Model::Drawer,
            drawer_at(k),
            Quat::IDENTITY,
            [176, 132, 90],
        ));
    }
    out.push(fixture(
        Model::Lever,
        LEVER_AT,
        Quat::from_rotation_x(FRAC_PI_2),
        [220, 50, 40],
    ));
    out.push(fixture(
        Model::Valve,
        VALVE_AT,
        Quat::IDENTITY,
        [200, 40, 40],
    ));
    // Station 8: the pistol and two magazines on their sides, two boxes of
    // rounds, and three spare magazines in the backpack.
    let b = ARMORY_BENCH;
    let side = Quat::from_rotation_z(FRAC_PI_2);
    let lying = |m: Model, x: f32, z: f32, turn: Quat, stashed: bool, color: [u8; 3]| PropSpawn {
        kind: PropKind::Model(m),
        at: Vec3::new(x, b.y + m.rest_height() + 0.002, z),
        yaw: 0.0,
        turn,
        stashed,
        station: ARMORY,
        color,
    };
    let gunmetal = [60, 64, 72];
    let mag = [90, 94, 102];
    let ammo = [70, 96, 60];
    out.push(lying(
        Model::Pistol,
        b.x - 0.1,
        b.z - 0.15,
        side,
        false,
        gunmetal,
    ));
    out.push(lying(
        Model::Magazine,
        b.x - 0.1,
        b.z + 0.15,
        side,
        false,
        mag,
    ));
    out.push(lying(
        Model::Magazine,
        b.x - 0.1,
        b.z + 0.25,
        side,
        false,
        mag,
    ));
    out.push(lying(
        Model::AmmoBox,
        b.x - 0.05,
        b.z - 0.45,
        Quat::IDENTITY,
        false,
        ammo,
    ));
    out.push(lying(
        Model::AmmoBox,
        b.x + 0.1,
        b.z - 0.45,
        Quat::IDENTITY,
        false,
        ammo,
    ));
    for k in 0..3 {
        let z = b.z + 0.3 + 0.1 * k as f32;
        out.push(lying(Model::Magazine, b.x + 0.15, z, side, true, mag));
    }
    // Station 10: the bow on its rack, flat; the arrows, out of sight;
    // the balloons.
    out.push(PropSpawn {
        kind: PropKind::Model(Model::Bow),
        at: BOW_RACK + Vec3::Y * (Model::Bow.rest_height() + 0.002),
        yaw: 0.0,
        // Flat, its limbs along the rack.
        turn: Quat::from_rotation_y(FRAC_PI_2) * Quat::from_rotation_z(FRAC_PI_2),
        stashed: false,
        station: ARCHERY,
        color: [150, 96, 52],
    });
    for k in 0..ARROWS {
        out.push(PropSpawn {
            kind: PropKind::Model(Model::Arrow),
            at: BOW_RACK
                + Vec3::new(
                    -0.15 + 0.02 * k as f32,
                    Model::Arrow.rest_height() + 0.002,
                    0.0,
                ),
            yaw: 0.0,
            turn: Quat::IDENTITY,
            stashed: true,
            station: ARCHERY,
            color: [220, 60, 50],
        });
    }
    let colors = [
        [230, 60, 60],
        [250, 200, 50],
        [70, 160, 240],
        [90, 200, 110],
        [240, 120, 200],
        [250, 140, 50],
        [160, 110, 240],
        [240, 240, 240],
    ];
    for (k, &(out_, up, _)) in BALLOONS.iter().enumerate() {
        out.push(PropSpawn {
            kind: PropKind::Model(Model::Balloon),
            at: Vec3::new(ARCHERY_SPOT.x, up, ARCHERY_SPOT.z + out_),
            yaw: 0.0,
            turn: Quat::IDENTITY,
            stashed: false,
            station: ARCHERY,
            color: colors[k],
        });
    }
    // Station 11: the harpoon, on its side.
    out.push(PropSpawn {
        kind: PropKind::Model(Model::Harpoon),
        at: HARPOON_STAND + Vec3::Y * (Model::Harpoon.rest_height() + 0.002),
        yaw: 0.0,
        turn: Quat::from_rotation_z(FRAC_PI_2),
        stashed: false,
        station: HARPOON,
        color: [200, 90, 40],
    });
    // Station 9: the plates.
    for p in PLATES {
        out.push(PropSpawn {
            kind: PropKind::Model(Model::Plate),
            at: p,
            yaw: 0.0,
            turn: Quat::IDENTITY,
            stashed: false,
            station: LANE,
            color: [236, 232, 220],
        });
    }
    out
}

/// A push button: its base's top centre, on the hand bench, and the lamp
/// on the wall it lights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonSpawn {
    pub at: Vec3,
    pub lamp: Vec3,
    pub color: [u8; 3],
}

/// The base's and the cap's half extents, and how far the cap travels, m.
pub const BUTTON_BASE: Vec3 = Vec3::new(0.045, 0.012, 0.045);
pub const BUTTON_CAP: Vec3 = Vec3::new(0.032, 0.012, 0.032);
pub const BUTTON_TRAVEL: f32 = 0.014;

pub const PORTAL_BUTTON_START: usize = 3;
pub const BOW_BUTTON_START: usize = 5;
pub const BOW_BUTTON_RESET: usize = 6;
pub const GUN_BUTTON_START: usize = 7;
pub const GUN_BUTTON_RESET: usize = 8;

pub fn buttons() -> Vec<ButtonSpawn> {
    let mut out: Vec<ButtonSpawn> = [
        (-0.25, [220, 60, 50]),
        (0.0, [240, 200, 40]),
        (0.25, [60, 190, 90]),
    ]
    .into_iter()
    .map(|(x, color)| ButtonSpawn {
        at: Vec3::new(x, BENCH_TOP + 2.0 * BUTTON_BASE.y, -0.7),
        lamp: Vec3::new(x, 1.45, WALL_FACE + 0.02),
        color,
    })
    .collect();
    for portal in crate::area::PORTALS {
        out.push(ButtonSpawn {
            at: Vec3::new(
                portal.button.x,
                portal.button.y + 2.0 * BUTTON_BASE.y,
                portal.button.z,
            ),
            lamp: Vec3::new(portal.arch.x, 2.38, portal.arch.z + 0.28),
            color: portal.color,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_playgrounds_board_is_its_whiteboard() {
        assert_eq!(Level::playground().board, Some(BOARD));
    }

    #[test]
    fn props_start_on_something_at_their_station() {
        let pieces = pieces();
        let loose = |p: &PropSpawn| {
            p.kind != PropKind::Orb
                && p.kind != PropKind::Model(Model::Balloon)
                && p.kind.joint().is_none()
        };
        for p in props().into_iter().filter(loose) {
            let below = p.at - Vec3::Y * (p.kind.rest_height() + 0.01);
            let on = pieces.iter().any(|q| {
                let d = (below - q.center).abs();
                q.turn == Quat::IDENTITY
                    && d.x <= q.half.x
                    && d.y <= q.half.y + 0.005
                    && d.z <= q.half.z
            });
            assert!(on, "{:?} at {:?} stands on a piece", p.kind, p.at);
            let s = STATIONS[p.station].spot;
            let flat = Vec3::new(p.at.x - s.x, 0.0, p.at.z - s.z).length();
            assert!(flat < 6.8, "{:?} is {flat} m from its station", p.kind);
        }
    }

    #[test]
    fn the_benches_are_within_reach_of_their_spots() {
        // The hand bench's front edge, and the prop table's near edge, about
        // half a metre from where you stand.
        let s1 = STATIONS[0].spot;
        assert!((((-0.8 + 0.3) - s1.z).abs() - 0.35).abs() < 0.05);
        let s2 = STATIONS[1].spot;
        assert!(((1.05 - 0.3) - s2.x - 0.35).abs() < 0.05);
    }
}

#[test]
fn the_room_fades_inside_the_orbs_circle() {
    assert_eq!(void_fade(VOID_CENTER + Vec3::Y * 1.6), 1.0);
    assert_eq!(void_fade(STATIONS[0].spot), 0.0);
    let edge = VOID_CENTER + Vec3::X * (VOID_RADIUS + 0.5 * VOID_EDGE);
    assert!((void_fade(edge) - 0.5).abs() < 0.01);
    // Station 5's spot is inside: the orb is seen in passthrough from it.
    assert_eq!(void_fade(STATIONS[4].spot), 1.0);
}
