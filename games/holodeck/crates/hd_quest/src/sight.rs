//! What stands between two points: the level's fixed pieces as boxes a
//! line of sight is tried against. The subtitle keeps in front of the
//! walls with it (`hud::Follow`), the marker's beam shows only where its
//! place can be seen (`Play::marker_seen`), and the scripted body sees no
//! farther than a wall (`body`).

use glam::Vec3;
use hd_sim::level::{self, Part};
use vp_sim::room::Piece;

/// A fixed piece, and whether it is glass.
#[derive(Clone, Copy, Debug)]
struct Solid {
    piece: Piece,
    glass: bool,
}

/// The level's fixed pieces.
#[derive(Clone, Debug, Default)]
pub struct Solids {
    solids: Vec<Solid>,
}

/// Pieces thinner than this in every direction but one stop no sight
/// worth the name (mullions, rails, legs), m.
const THIN: f32 = 0.04;

impl Solids {
    /// Every fixed piece of the level (`level::parts`), but its slimmest
    /// sticks.
    pub fn of_level() -> Solids {
        let solids = level::parts()
            .into_iter()
            .filter(|(p, _)| {
                let h = p.half;
                let slim = [h.x, h.y, h.z].iter().filter(|&&e| e < THIN).count();
                slim < 2
            })
            .map(|(piece, part)| Solid {
                piece,
                glass: matches!(part, Part::Glass | Part::ShuttleGlass),
            })
            .collect();
        Solids { solids }
    }

    /// Nothing at all: for tests of a panel in the open.
    pub fn none() -> Solids {
        Solids::default()
    }

    /// Whether a fixed piece lies between `a` and `b`. Glass is in the way
    /// of a thing that must be in front of it (`through_glass` false), not
    /// of a look (`through_glass` true).
    pub fn blocks(&self, a: Vec3, b: Vec3, through_glass: bool) -> bool {
        self.solids
            .iter()
            .any(|s| !(through_glass && s.glass) && crossed(&s.piece, a, b))
    }
}

/// Whether the segment from `a` to `b` passes through `piece` (a slab test
/// in the piece's own frame). The ends are drawn in a little, so that a
/// point lying on a face is not behind it.
fn crossed(piece: &Piece, a: Vec3, b: Vec3) -> bool {
    let inv = piece.turn.inverse();
    let o = inv * (a - piece.center);
    let d = inv * (b - a);
    let (mut t0, mut t1) = (0.02_f32, 0.98_f32);
    for k in 0..3 {
        let (o, d, h) = (o[k], d[k], piece.half[k]);
        if d.abs() < 1e-6 {
            if o.abs() > h {
                return false;
            }
            continue;
        }
        let (near, far) = ((-h - o) / d, (h - o) / d);
        let (near, far) = if near < far { (near, far) } else { (far, near) };
        t0 = t0.max(near);
        t1 = t1.min(far);
        if t0 > t1 {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wall_is_in_the_way_and_the_arch_is_not() {
        let s = Solids::of_level();
        let inside = Vec3::new(0.0, 1.6, level::DECK_CENTER.y);
        // Through Deck 7's far wall.
        let behind = Vec3::new(-level::DECK_HALF.x - 2.0, 1.6, level::DECK_CENTER.y);
        assert!(s.blocks(inside, behind, true));
        // Across the deck: nothing.
        let across = Vec3::new(2.0, 1.2, level::DECK_CENTER.y + 1.0);
        assert!(!s.blocks(inside, across, true));
        // Out through the arch.
        let z = 0.5 * (level::ARCH_Z.0 + level::ARCH_Z.1);
        let a = Vec3::new(level::THRESHOLD_X - 1.5, 1.5, z);
        let b = Vec3::new(level::THRESHOLD_X + 1.5, 1.5, z);
        assert!(!s.blocks(a, b, true));
    }

    #[test]
    fn glass_stops_a_panel_and_not_a_look() {
        let s = Solids::of_level();
        let pane = level::glass()[0];
        let n = pane.turn
            * if pane.half.x < pane.half.z {
                Vec3::X
            } else {
                Vec3::Z
            };
        let (a, b) = (pane.center - n * 0.6, pane.center + n * 0.6);
        assert!(s.blocks(a, b, false));
        assert!(!s.blocks(a, b, true), "a look goes through the glass");
    }
}
