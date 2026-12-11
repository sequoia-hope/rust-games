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
