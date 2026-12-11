//! Deck 5 with hands alone: the arms are tentacles, and a tentacle held
//! still is still.

mod common;

use common::*;
use hd_sim::level;
use hd_sim::vp_sim::{LEFT, RIGHT, Tuning};
use hd_sim::{Beat, Game};

fn in_deck5() -> (Hands, Game) {
    let mut g = Game::new(Tuning::default());
    let mut h = Hands::at(level::START, 0.0);
    g.skip_to(Beat::Tentacles);
    h.stand(&mut g, level::DECK5_SPOT, level::DECK5_YAW);
    h.pose = [h.hand(-0.25, 1.1, 0.3), h.hand(0.25, 1.1, 0.3)];
    (h, g)
}

/// The most any bead of either tentacle moves in a frame, over `secs`.
fn most_moved(h: &mut Hands, g: &mut Game, secs: f32) -> f32 {
    let mut most = 0.0f32;
    let frames = (secs / FRAME) as usize;
    let mut was = [g.tentacles()[LEFT].clone(), g.tentacles()[RIGHT].clone()];
    for _ in 0..frames {
        h.frame(g);
        for s in [LEFT, RIGHT] {
            let now = g.tentacles()[s].clone();
            if let (Some(a), Some(b)) = (&was[s], &now) {
                for (p, q) in a.at.iter().zip(&b.at) {
                    most = most.max(p.distance(*q));
                }
            }
            was[s] = now;
        }
    }
    most
}

#[test]
fn held_still_the_tentacles_come_to_rest() {
    let (mut h, mut g) = in_deck5();
    h.run(&mut g, 4.0);
    assert!(g.tentacles().iter().all(Option::is_some));
    let moved = most_moved(&mut h, &mut g, 2.0);
    // Deck 5 is a kilometre out, where a position in the world is good to
    // a twentieth of a millimetre: a bead may flicker by that, no more.
    assert!(moved < 0.0002, "a bead moved {moved} m in a frame");
}

/// A snap turn and a teleport carry the tentacles with the player: they
/// arrive as they hung, and do not swing.
#[test]
fn a_turn_or_a_teleport_does_not_fling_the_tentacles() {
    let (mut h, mut g) = in_deck5();
    // Back from the belt, so nothing the tentacles rest on is left
    // behind by the moves.
    let (yaw, back) = (h.yaw, h.point(0.0, 0.0, -0.6));
    h.stand(&mut g, back, yaw);
    h.run(&mut g, 4.0);
    // A snap turn of 30 degrees, as the client makes it.
    let feet = h.feet;
    h.stand(&mut g, feet, yaw + 30f32.to_radians());
    let turned = most_moved(&mut h, &mut g, 1.0);
    // Then a step aside, as a teleport makes it.
    let (yaw, aside) = (h.yaw, h.point(0.5, 0.0, 0.0));
    h.stand(&mut g, aside, yaw);
    let moved = most_moved(&mut h, &mut g, 1.0);
    assert!(
        turned < 0.0005,
        "after a turn a bead moved {turned} m in a frame"
    );
    assert!(
        moved < 0.0005,
        "after a teleport a bead moved {moved} m in a frame"
    );
}
