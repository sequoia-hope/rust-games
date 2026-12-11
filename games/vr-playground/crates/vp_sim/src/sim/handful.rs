//! A handful: props a game has a hand carry in its fist or its cupped
//! palm (food scooped out of a pan), as many at once as it likes. None of
//! them is held: each rides the hand at its own place, out of the world's
//! collisions, until the game lets it go, moving as that part of the hand
//! was moving.

use super::*;

impl Sim {
    /// Carries prop `i` in hand `h`, at `local` in the hand's frame (palm
    /// down, fingers -Z), until `untuck`. Out of any hand that held it and
    /// off any rope.
    pub fn tuck(&mut self, i: usize, h: usize, local: Pose) {
        self.detach_prop_from_hands(i);
        self.remove_pull_ropes_for_target(i);
        self.props[i].tucked = Some((h, local));
        self.ride(i);
        let to = self.hand_pose(h).then(local);
        self.world.bodies[self.props[i].body].set_position(to_r(to), true);
    }

    /// The hand carrying prop `i` (`tuck`), if one is.
    pub fn tucked(&self, i: usize) -> Option<usize> {
        self.props[i].tucked.map(|(h, _)| h)
    }

    /// Lets prop `i` go from the hand carrying it, moving as that part of
    /// the hand moves: poured, dropped or flung.
    pub fn untuck(&mut self, i: usize) {
        let Some((h, _)) = self.props[i].tucked.take() else {
            return;
        };
        let at = self.prop_pose(i).position;
        let (v, w) = self.velocity(h, 3, at);
        let p = &self.props[i];
        let (body, collider) = (p.body, p.collider);
        let b = &mut self.world.bodies[body];
        b.set_body_type(RigidBodyType::Dynamic, true);
        b.set_linvel(rv(v), true);
        b.set_angvel(rv(w), true);
        self.world.colliders[collider].set_collision_groups(prop_groups(true));
    }

    /// Hand `h` lets go of what it holds, without a throw: a game deciding
    /// the hand meant something else.
    pub fn let_go(&mut self, h: usize) {
        self.release(h, false);
    }
}
