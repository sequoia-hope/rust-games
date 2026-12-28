//! What a frame draws besides the course: the riders on their boards (the
//! player's own as only the board and boots when seen through their eyes),
//! the player's hands where the controllers are, and the riders' shadows.
//! Each part is a box or a ball, placed: no GPU here.

use glam::{Mat4, Quat, Vec3, Vec4};
use pk_xr::view::Pose;

use crate::mesh::{Rgb, limb};
use crate::play::{Body, RiderView, turn};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Box,
    Ball,
}

/// One part of a rider: a unit shape, where it goes and its colour.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub shape: Shape,
    pub model: Mat4,
    pub tint: Rgb,
}

/// A rider's colours: jacket, trousers, board.
pub fn colours(character: usize) -> [Rgb; 3] {
    [
        [[0.86, 0.16, 0.14], [0.13, 0.14, 0.2], [0.95, 0.78, 0.1]],
        [[0.1, 0.62, 0.66], [0.2, 0.2, 0.26], [0.9, 0.3, 0.55]],
        [[0.95, 0.6, 0.08], [0.16, 0.2, 0.16], [0.15, 0.5, 0.9]],
        [[0.55, 0.25, 0.8], [0.12, 0.12, 0.16], [0.3, 0.85, 0.5]],
    ][character % 4]
}

const DARK: Rgb = [0.08, 0.08, 0.1];
const SKIN: Rgb = [0.85, 0.66, 0.55];

/// How far apart the feet are on the board, each side of its middle.
const STANCE: f32 = 0.25;

/// The board's frame in the world: its base's middle, x to the right of the
/// way it points, -z along it.
pub fn board(r: &RiderView) -> Mat4 {
    let mut q = turn(r.yaw);
    if let Some(t) = r.crashed {
        // A tumble, slowing as it goes.
        let k = (t / 1.8).clamp(0.0, 1.0);
        q *= Quat::from_rotation_x(-9.0 * k * (1.0 - 0.5 * k))
            * Quat::from_rotation_z(1.2 * (1.0 - k));
    } else if r.airborne {
        q *= Quat::from_rotation_x(-r.flip);
    } else {
        // On the snow: flat to it, and up on the edge of the carve.
        q = Quat::from_rotation_arc(Vec3::Y, r.normal) * q;
        q *= Quat::from_rotation_z(-0.42 * r.lean);
    }
    Mat4::from_rotation_translation(q.normalize(), r.pos)
}

fn part(out: &mut Vec<Piece>, frame: Mat4, shape: Shape, local: Mat4, tint: Rgb) {
    out.push(Piece {
        shape,
        model: frame * local,
        tint,
    });
}

fn boxed(center: Vec3, size: Vec3, rot: Quat) -> Mat4 {
    Mat4::from_scale_rotation_translation(size, rot, center)
}

/// A rider's parts. `whole` is the rider seen from outside; without it,
/// only what a rider sees of themselves looking down: the board and boots.
pub fn rider(r: &RiderView, whole: bool) -> Vec<Piece> {
    let f = board(r);
    let [jacket, trousers, deck] = colours(r.character);
    let mut out = Vec::new();
    let id = Quat::IDENTITY;
    // The board, its nose and tail turned up.
    part(
        &mut out,
        f,
        Shape::Box,
        boxed(Vec3::Y * 0.013, Vec3::new(0.27, 0.026, 1.3), id),
        deck,
    );
    for end in [-1.0, 1.0] {
        part(
            &mut out,
            f,
            Shape::Box,
            boxed(
                Vec3::new(0.0, 0.04, end * 0.74),
                Vec3::new(0.25, 0.024, 0.22),
                Quat::from_rotation_x(end * 0.3),
            ),
            deck,
        );
    }
    for foot in [-STANCE, STANCE] {
        part(
            &mut out,
            f,
            Shape::Box,
            boxed(Vec3::new(0.0, 0.1, foot), Vec3::new(0.3, 0.15, 0.13), id),
            DARK,
        );
    }
    if !whole {
        return out;
    }
    // The body stands across the board, chest to its right, knees bent as
    // deep as the crouch.
    let c = r.crouch.clamp(0.0, 1.0);
    let hip = Vec3::new(0.02 - 0.1 * c, 0.9 - 0.36 * c, 0.0);
    let shoulder = hip + Vec3::new(0.06 + 0.2 * c, 0.5 - 0.08 * c, -0.04);
    for foot in [-STANCE, STANCE] {
        let ankle = Vec3::new(0.0, 0.17, foot);
        let top = hip + Vec3::Z * foot * 0.4;
        let knee = (ankle + top) * 0.5 + Vec3::new(0.1 + 0.22 * c, 0.0, 0.0);
        part(
            &mut out,
            f,
            Shape::Box,
            limb(ankle, knee, 0.14, 0.14),
            trousers,
        );
        part(
            &mut out,
            f,
            Shape::Box,
            limb(knee, top, 0.16, 0.16),
            trousers,
        );
    }
    part(
        &mut out,
        f,
        Shape::Box,
        limb(hip, shoulder, 0.24, 0.4),
        jacket,
    );
    let head = shoulder + Vec3::new(0.02, 0.19, -0.03);
    part(
        &mut out,
        f,
        Shape::Ball,
        boxed(head, Vec3::splat(0.25), id),
        DARK,
    );
    part(
        &mut out,
        f,
        Shape::Box,
        boxed(
            head + Vec3::new(0.03, -0.03, -0.085),
            Vec3::new(0.15, 0.1, 0.1),
            id,
        ),
        SKIN,
    );
    part(
        &mut out,
        f,
        Shape::Box,
        boxed(
            head + Vec3::new(0.03, 0.01, -0.11),
            Vec3::new(0.17, 0.065, 0.07),
            id,
        ),
        [0.95, 0.55, 0.1],
    );
    // The arms: out along the board for balance; one down to the board's
    // edge in a grab.
    for (side, grabbing) in [(-1.0, false), (1.0, r.grab.is_some())] {
        let from = shoulder + Vec3::new(0.0, -0.05, side * 0.2);
        let hand = if grabbing {
            Vec3::new(0.16, 0.08, side * 0.32)
        } else {
            from + Vec3::new(0.12, -0.3 + 0.1 * c, side * 0.3)
        };
        let elbow = (from + hand) * 0.5 + Vec3::new(0.05, -0.03, side * 0.05);
        part(&mut out, f, Shape::Box, limb(from, elbow, 0.1, 0.1), jacket);
        part(
            &mut out,
            f,
            Shape::Box,
            limb(elbow, hand, 0.09, 0.09),
            jacket,
        );
        part(
            &mut out,
            f,
            Shape::Box,
            boxed(hand, Vec3::splat(0.11), id),
            DARK,
        );
    }
    out
}

/// The player's hands: a mitten at each controller that is tracked. `rig`
/// is the room in the world.
pub fn hands(body: &Body, rig: Pose, character: usize) -> Vec<Piece> {
    let [jacket, _, _] = colours(character);
    let mut out = Vec::new();
    for hand in &body.touch.hands {
        let Some(p) = hand.pose else { continue };
        let at = rig.then(p);
        // A closed hand is a smaller hand.
        let grip = 1.0 - 0.25 * hand.squeeze.clamp(0.0, 1.0);
        out.push(Piece {
            shape: Shape::Box,
            model: at.to_mat4()
                * boxed(
                    Vec3::new(0.0, 0.0, -0.02),
                    Vec3::new(0.085, 0.06 * grip + 0.03, 0.15 * grip),
                    Quat::IDENTITY,
                ),
            tint: DARK,
        });
        out.push(Piece {
            shape: Shape::Box,
            model: at.to_mat4()
                * boxed(
                    Vec3::new(0.0, 0.0, 0.085),
                    Vec3::new(0.09, 0.09, 0.07),
                    Quat::IDENTITY,
                ),
            tint: jacket,
        });
    }
    out
}

/// The riders' shadows for the snow's shader: where each is, and how wide.
pub fn blobs(riders: &[RiderView]) -> [Vec4; 2] {
    let mut out = [Vec4::ZERO; 2];
    for (o, r) in out.iter_mut().zip(riders) {
        *o = (r.pos + Vec3::Y * 0.3).extend(0.6);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::{Play, Setup};
    use crate::tuning::Tuning;
    use pk_xr::touch::Touch;

    fn at_gate() -> (Play, Body) {
        let mut p = Play::new(Tuning::default(), Setup::default());
        let b = Body {
            head: Pose::new(Vec3::new(0.0, 1.7, 0.0), Quat::IDENTITY),
            touch: Touch::default(),
        };
        p.start(b.head);
        p.update(1.0 / 72.0, &b);
        (p, b)
    }

    #[test]
    fn the_board_is_under_the_players_feet_and_nothing_of_them_is_at_their_eyes() {
        let (play, b) = at_gate();
        let me = play.riders()[0];
        let eye = play.rig().apply(b.head.position);
        let pieces = rider(&me, false);
        assert_eq!(pieces.len(), 5, "the board, its ends and two boots");
        for p in &pieces {
            let c = p.model.transform_point3(Vec3::ZERO);
            assert!(
                (c - eye).length() > 1.2,
                "a piece is {} from the eyes",
                (c - eye).length()
            );
            assert!(c.y < eye.y - 1.3, "and it is underfoot");
        }
        // The board points down the course, the way the player looks.
        let nose = board(&me).transform_vector3(Vec3::NEG_Z);
        let looks = play.rig().orientation * (b.head.orientation * Vec3::NEG_Z);
        assert!(nose.dot(looks) > 0.9, "{nose} against {looks}");
    }

    #[test]
    fn a_whole_rider_stands_on_the_board_about_as_tall_as_a_person() {
        let (play, _) = at_gate();
        let mut me = play.riders()[0];
        me.crouch = 0.0;
        let f = board(&me).inverse();
        let mut top = 0.0f32;
        for p in rider(&me, true) {
            for corner in 0..8 {
                let c = Vec3::new(
                    if corner & 1 == 0 { -0.5 } else { 0.5 },
                    if corner & 2 == 0 { -0.5 } else { 0.5 },
                    if corner & 4 == 0 { -0.5 } else { 0.5 },
                );
                let local = f.transform_point3(p.model.transform_point3(c));
                assert!(local.y > -0.02, "nothing of the rider is under the board");
                top = top.max(local.y);
            }
        }
        assert!((1.55..1.95).contains(&top), "the rider is {top} m tall");
        me.crouch = 1.0;
        let low = rider(&me, true)
            .iter()
            .map(|p| f.transform_point3(p.model.transform_point3(Vec3::ZERO)).y)
            .fold(0.0, f32::max);
        assert!(low < top - 0.3, "and crouches");
    }

    #[test]
    fn hands_are_where_the_controllers_are() {
        let (play, mut b) = at_gate();
        assert!(
            hands(&b, play.rig(), 0).is_empty(),
            "untracked hands are not drawn"
        );
        let p = Pose::new(Vec3::new(0.3, 1.1, -0.4), Quat::IDENTITY);
        b.touch.hands[1].pose = Some(p);
        let h = hands(&b, play.rig(), 0);
        assert_eq!(h.len(), 2);
        let want = play.rig().apply(p.position);
        assert!((h[0].model.transform_point3(Vec3::ZERO) - want).length() < 0.05);
    }
}
