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
//! ```

use glam::Vec3;
use std::f32::consts::{FRAC_PI_2, PI};

/// What a fixed piece is made of, for the renderer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Floor,
    Wood,
    Wall,
    Metal,
}

/// A fixed box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub center: Vec3,
    pub half: Vec3,
    pub surface: Surface,
    /// sRGB.
    pub color: [u8; 3],
}

const fn piece(center: [f32; 3], half: [f32; 3], surface: Surface, color: [u8; 3]) -> Piece {
    Piece {
        center: Vec3::from_array(center),
        half: Vec3::from_array(half),
        surface,
        color,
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

pub const STATIONS: [Station; 5] = [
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
];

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
            });
        }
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
    });
    legs(stand.0, stand.1, &mut out);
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
    out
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
        }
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

/// A prop where it starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PropSpawn {
    pub kind: PropKind,
    pub at: Vec3,
    pub yaw: f32,
    /// The station it belongs to, for putting it back.
    pub station: usize,
    pub color: [u8; 3],
}

/// Every prop, where it starts.
pub fn props() -> Vec<PropSpawn> {
    let mut out = Vec::new();
    let mut put = |kind: PropKind, x: f32, top: f32, z: f32, yaw: f32, station: usize, color| {
        out.push(PropSpawn {
            kind,
            at: Vec3::new(x, top + kind.rest_height() + 0.002, z),
            yaw,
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
    // Station 5: the orb, in the air.
    out.push(PropSpawn {
        kind: PropKind::Orb,
        at: ORB_HOME,
        yaw: 0.0,
        station: 4,
        color: [120, 200, 255],
    });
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

pub fn buttons() -> Vec<ButtonSpawn> {
    [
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
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn props_start_on_something_at_their_station() {
        let pieces = pieces();
        for p in props().into_iter().filter(|p| p.kind != PropKind::Orb) {
            let below = p.at - Vec3::Y * (p.kind.rest_height() + 0.01);
            let on = pieces.iter().any(|q| {
                let d = (below - q.center).abs();
                d.x <= q.half.x && d.y <= q.half.y + 0.005 && d.z <= q.half.z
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
