//! Station 10, balloon archery: a bow, arrows from a quiver over the
//! shoulder, balloons drifting over the field.
//!
//! **Nock**: with the bow in one hand, close the other over the shoulder
//! and an arrow comes out of the quiver, pinched at its nock. Bring the
//! nock to the string's middle and it clicks on; the pinching hand now
//! holds the string. **Draw** back along the bow (up to 0.6 m) and open
//! the hand: the arrow leaves at a speed in proportion to the draw. In
//! flight it falls and turns along its path; it pops the first balloon it
//! meets, sticks in anything fixed, and knocks loose things about.
//! Popped balloons come back a few seconds later. Arrows let go of over
//! the shoulder go back in the quiver, and when it is empty the oldest
//! arrow out comes back to it.

use super::*;

/// How near the string's middle an arrow's nock must come to nock, m.
const NOCK_REACH: f32 = 0.12;
/// The least draw that shoots; less, and the arrow just drops, m.
const DRAW_LEAST: f32 = 0.08;
/// How long a popped balloon stays gone, s.
const BALLOON_BACK: f32 = 3.0;
/// How far an arrow may fly before it is back in the quiver, m.
const ARROW_FAR: f32 = 120.0;

/// An arrow's state, while it isn't a plain prop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Arrow {
    /// On a bow's string, drawn back so far, by this hand.
    Nocked { bow: usize, hand: usize, draw: f32 },
    /// In flight at this velocity.
    Flying { v: Vec3, from: Vec3, bow: usize },
    /// Stuck in something fixed.
    Stuck,
}

/// The archery tally.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArcheryStats {
    pub arrows: u32,
    /// Each pop's distance from the stand, m.
    pub pops: Vec<f32>,
    /// Each arrow's draw, m.
    pub draws: Vec<f32>,
}

impl ArcheryStats {
    pub fn line(&self) -> String {
        let mean = if self.draws.is_empty() {
            0.0
        } else {
            self.draws.iter().sum::<f32>() / self.draws.len() as f32
        };
        let band = |lo: f32, hi: f32| self.pops.iter().filter(|&&d| d >= lo && d < hi).count();
        format!(
            "archery: {} pops from {} arrows (under 12 m {}, 12-22 m {}, past 22 m {}); draw {:.2} m, {:.2} on average",
            self.pops.len(),
            self.arrows,
            band(0.0, 12.0),
            band(12.0, 22.0),
            band(22.0, f32::INFINITY),
            self.draws.last().copied().unwrap_or(0.0),
            mean,
        )
    }
}

impl Sim {
    /// Whether prop `i` is a `m`.
    pub(super) fn is(&self, i: usize, m: Model) -> bool {
        self.props[i].spawn.kind == PropKind::Model(m)
    }

    /// Whether prop `i` is any kind of arrow (standard or rope).
    pub(super) fn is_arrow(&self, i: usize) -> bool {
        self.is(i, Model::Arrow) || self.is(i, Model::RopeArrow)
    }

    /// The bow hand `h` holds.
    pub(super) fn bow_in(&self, h: usize) -> Option<usize> {
        self.holding(h).filter(|&p| self.is(p, Model::Bow))
    }

    /// The arrow nocked on `bow`, and the hand drawing it.
    pub fn nocked_on(&self, bow: usize) -> Option<(usize, usize, f32)> {
        self.props
            .iter()
            .enumerate()
            .find_map(|(i, p)| match p.arrow {
                Some(Arrow::Nocked { bow: b, hand, draw }) if b == bow => Some((i, hand, draw)),
                _ => None,
            })
    }

    /// Whether arrow `i` is in the air.
    pub fn in_flight(&self, i: usize) -> bool {
        matches!(self.props[i].arrow, Some(Arrow::Flying { .. }))
    }

    pub fn balloon_popped(&self, i: usize) -> bool {
        self.is(i, Model::Balloon) && self.props[i].stashed
    }

    /// Hand `h` drawing a string: it holds nothing else.
    pub(super) fn drawing(&self, h: usize) -> bool {
        self.props
            .iter()
            .any(|p| matches!(p.arrow, Some(Arrow::Nocked { hand, .. }) if hand == h))
    }

    /// Where a nocked arrow is drawn, with its bow as drawn.
    pub(super) fn nocked_pose(&self, drawn: &[Pose], i: usize) -> Option<Pose> {
        match self.props[i].arrow? {
            Arrow::Nocked { bow, draw, .. } => Some(drawn[bow].then(model::nocked(draw))),
            _ => None,
        }
    }

    /// Hand `h` closing over the shoulder while the other holds a bow: an
    /// arrow out of the quiver (rope arrow if the bow hand's face button is
    /// held and one is available). Whether it did.
    pub(super) fn draw_from_quiver(&mut self, h: usize, at: Vec3) -> bool {
        if self.bow_in(1 - h).is_none() || !self.in_backpack(h) {
            return false;
        }
        let want_rope = self.hands[1 - h].button;
        let pick_kind = |target_model: Model| -> Option<usize> {
            let arrows: Vec<usize> = (0..self.props.len())
                .filter(|&i| self.is(i, target_model))
                .collect();
            let spare = arrows.iter().copied().find(|&i| self.props[i].stashed);
            spare.or_else(|| {
                arrows
                    .iter()
                    .copied()
                    .filter(|&i| {
                        self.props[i].held_by.is_none()
                            && !matches!(self.props[i].arrow, Some(Arrow::Nocked { .. }))
                    })
                    .min_by_key(|&i| self.props[i].shot_at)
            })
        };
        let a = if want_rope {
            pick_kind(Model::RopeArrow).or_else(|| pick_kind(Model::Arrow))
        } else {
            pick_kind(Model::Arrow)
        };
        let Some(a) = a else { return false };
        self.remove_pull_rope_for_arrow(a);
        self.extinguish_arrow(a);
        let p = &mut self.props[a];
        p.stashed = false;
        p.last_world_pos = None;
        p.arrow = None;
        let b = &mut self.world.bodies[p.body];
        b.set_body_type(RigidBodyType::Dynamic, true);
        b.set_position(to_r(Pose::at(at)), true);
        self.world.colliders[p.collider].set_collision_groups(prop_groups(true));
        self.grab(h, a, true);
        self.events.push(Event::Quiver { hand: h, arrow: a });
        true
    }

    /// An arrow let go of over the shoulder goes back in the quiver.
    pub(super) fn put_in_quiver(&mut self, h: usize, p: usize) {
        if self.is_arrow(p) && self.in_backpack(h) {
            self.hide(p);
        }
    }

    /// Takes the arrow off its string or out of the air when a hand takes
    /// it.
    pub(super) fn arrow_taken(&mut self, p: usize) {
        self.remove_pull_rope_for_arrow(p);
        if self.props[p].arrow.take().is_some() {
            self.world.bodies[self.props[p].body].set_body_type(RigidBodyType::Dynamic, true);
            self.world.colliders[self.props[p].collider].set_collision_groups(prop_groups(true));
        }
    }

    /// The bow and its arrows each step: nocking, drawing, loosing, flight,
    /// and the balloons drifting.
    pub(super) fn archery(&mut self, dt: f32) {
        for h in 0..2 {
            self.nock(h);
        }
        self.draw_strings();
        self.fly_arrows(dt);
        self.balloons(dt);
    }

    /// An arrow held in hand `h` with its nock at the string of the bow
    /// in the other hand clicks on.
    fn nock(&mut self, h: usize) {
        let (Some(a), Some(bow)) = (self.holding(h), self.bow_in(1 - h)) else {
            return;
        };
        if !self.is_arrow(a) || self.nocked_on(bow).is_some() {
            return;
        }
        let nock = self.prop_pose(a).apply(Vec3::Z * model::ARROW_HALF);
        let rest = self.prop_pose(bow).apply(model::NOCK_REST);
        if (nock - rest).length() > NOCK_REACH {
            return;
        }
        self.hand_over(h);
        let draw = self.draw_of(bow, h);
        self.props[a].arrow = Some(Arrow::Nocked { bow, hand: h, draw });
        self.ride(a);
        self.bow_hands(bow, false);
        self.hands[h].buzz = self.hands[h].buzz.max(0.5);
        self.events.push(Event::Nock { arrow: a, bow });
    }

    /// How far hand `h` has the string of `bow` drawn back.
    fn draw_of(&self, bow: usize, h: usize) -> f32 {
        let Some(at) = self.reach_of(h) else {
            return 0.0;
        };
        let local = self.prop_pose(bow).inverse().apply(at);
        (local.z - model::NOCK_REST.z).clamp(0.0, model::DRAW_MAX)
    }

    /// Whether the hands pass through the bow: while one draws it.
    fn bow_hands(&mut self, bow: usize, solid: bool) {
        let c = self.props[bow].collider;
        self.world.colliders[c].set_collision_groups(prop_groups(solid));
    }

    fn draw_strings(&mut self) {
        for a in 0..self.props.len() {
            let Some(Arrow::Nocked { bow, hand, .. }) = self.props[a].arrow else {
                continue;
            };
            let draw = self.draw_of(bow, hand);
            let still_held = self.props[bow].held_by.is_some_and(|g| g != hand);
            if !still_held || self.hands[hand].target.is_none() {
                // The bow went: the arrow drops.
                self.drop_arrow(a, bow);
                continue;
            }
            if self.hands[hand].closed {
                self.props[a].arrow = Some(Arrow::Nocked { bow, hand, draw });
                let on = self.prop_pose(bow).then(model::nocked(draw));
                self.world.bodies[self.props[a].body].set_next_kinematic_position(to_r(on));
                // The string's pull, in the drawing hand.
                let frac = draw / model::DRAW_MAX;
                // Firmer at the stop, so the hand knows it is at full draw.
                let pull = if frac > 0.98 { 0.5 } else { 0.08 + 0.25 * frac };
                self.hands[hand].buzz = self.hands[hand].buzz.max(pull);
                continue;
            }
            if draw < DRAW_LEAST {
                self.drop_arrow(a, bow);
                continue;
            }
            self.loose(a, bow, hand, draw);
        }
    }

    fn drop_arrow(&mut self, a: usize, bow: usize) {
        self.props[a].arrow = None;
        self.bow_hands(bow, true);
        let p = &mut self.props[a];
        p.hands_off_until = self.steps + (0.3 * self.tuning.physics_hz) as u64;
        self.world.bodies[p.body].set_body_type(RigidBodyType::Dynamic, true);
        self.world.colliders[p.collider].set_collision_groups(prop_groups(false));
    }

    fn loose(&mut self, a: usize, bow: usize, hand: usize, draw: f32) {
        let pose = self.prop_pose(bow).then(model::nocked(draw));
        let speed = model::ARROW_SPEED * draw / model::DRAW_MAX;
        let mut pose = pose;
        if let Some(dir) = self.assisted(a, pose, speed) {
            pose.rotation = Quat::from_rotation_arc(Vec3::NEG_Z, dir);
        }
        let v = pose.rotation * Vec3::NEG_Z * speed;
        self.props[a].arrow = Some(Arrow::Flying {
            v,
            from: pose.position,
            bow,
        });
        self.props[a].shot_at = self.steps;
        self.world.bodies[self.props[a].body].set_position(to_r(pose), true);
        self.bow_hands(bow, true);
        self.archery.arrows += 1;
        self.archery.draws.push(draw);
        self.hands[hand].buzz = 1.0;
        if let Some(holder) = self.props[bow].held_by {
            self.hands[holder].buzz = self.hands[holder].buzz.max(0.6);
        }
        self.on_arrow_loose_rope(a, bow);
        self.events.push(Event::Loose {
            arrow: a,
            draw,
            speed,
        });
    }

    /// Where an arrow loosed from `pose` at `speed` should fly to meet the
    /// thing it was all but aimed at: the prop nearest its line among those
    /// it is within the cone of. A prop's cone is its own
    /// (`set_aim_assist`), and for a rope arrow at a thing marked for a
    /// rope (`set_rope_target`) at least `Tuning::rope_assist`. The way
    /// there allows for the arrow's fall, and leads a thing on the move.
    fn assisted(&self, a: usize, pose: Pose, speed: f32) -> Option<Vec3> {
        if speed < 1.0 {
            return None;
        }
        let rope = self.is(a, Model::RopeArrow);
        let dir = pose.rotation * Vec3::NEG_Z;
        self.props
            .iter()
            .enumerate()
            .filter(|(_, p)| !p.stashed && p.held_by.is_none())
            .filter_map(|(i, p)| {
                let cone = if rope && p.rope_target {
                    p.assist.max(self.tuning.rope_assist)
                } else {
                    p.assist
                }
                .to_radians();
                if cone <= 0.0 {
                    return None;
                }
                // Where it will be when the arrow gets there, if it is
                // on its way somewhere (a drifting balloon).
                let at = self.prop_pose(i).position - pose.position;
                let v = self.prop_velocity(i);
                let mut to = at;
                for _ in 0..3 {
                    to = at + v * (to.length() / speed);
                }
                let t = to.length() / speed;
                let aim = (to - 0.5 * GRAVITY * t * t).normalize_or_zero();
                let off = dir.angle_between(aim);
                (aim != Vec3::ZERO && off <= cone).then_some((off, aim))
            })
            .min_by(|x, y| x.0.total_cmp(&y.0))
            .map(|(_, aim)| aim)
    }

    /// Arrows in the air: they fall, turn along their path, and stop at
    /// the first thing they meet.
    fn fly_arrows(&mut self, dt: f32) {
        for a in 0..self.props.len() {
            let Some(Arrow::Flying { v, from, bow }) = self.props[a].arrow else {
                continue;
            };
            let pose = self.prop_pose(a);
            let tip = pose.apply(Vec3::NEG_Z * model::ARROW_HALF);
            let v2 = v + GRAVITY * dt;
            let step = v2 * dt;
            let len = step.length();
            let filter = QueryFilter::new()
                .groups(groups(Group::ALL, Group::ALL ^ G_HAND))
                .exclude_collider(self.props[a].collider)
                .exclude_collider(self.props[bow].collider);
            let hit = self
                .world
                .cast_ray(&Ray::new(rv(tip), rv(step / len)), len, true, filter);
            if let Some((c, toi)) = hit {
                let at = tip + step / len * toi;
                self.arrow_hits(a, c, at, v2);
                continue;
            }
            let dir = v2.normalize();
            let to = Pose::new(
                pose.position + step,
                Quat::from_rotation_arc(Vec3::NEG_Z, dir),
            );
            self.world.bodies[self.props[a].body].set_next_kinematic_position(to_r(to));
            self.props[a].arrow = Some(Arrow::Flying { v: v2, from, bow });
            // Gone: too far, or well below where it was loosed (and below every
            // floor: Beacon Ridge's landing field is 7 m down).
            if (to.position - from).length() > ARROW_FAR || to.position.y < from.y.min(0.0) - 15.0 {
                self.hide(a);
                self.props[a].arrow = None;
            }
        }
    }

    /// Arrow `a` met collider `c` at `at`, flying at `v`.
    fn arrow_hits(&mut self, a: usize, c: ColliderHandle, at: Vec3, v: Vec3) {
        let dir = v.normalize();
        let struck = self.props.iter().position(|p| p.collider == c);
        self.events.push(Event::ArrowHit {
            arrow: a,
            hit: struck,
        });
        let kind = if self.is(a, Model::RopeArrow) {
            HitKind::RopeArrow
        } else if self.is_arrow_burning(a) {
            HitKind::FireArrow
        } else {
            HitKind::Arrow
        };
        let force = v.length() * model::Model::Arrow.mass();
        let balloon = struck.is_some_and(|b| self.is(b, Model::Balloon));
        // Knocks it, pops a balloon, sparks, sounds.
        self.impact(kind, at, v, force, struck);
        if balloon {
            // Through the balloon, on its way.
            return;
        }
        self.on_arrow_hit_fire(a, at);
        self.on_arrow_hit_rope(a, c, struck, at);
        self.on_arrow_hit_destruct(struck, at, v);
        // In a little way, and stuck there.
        let sunk = Pose::new(
            at - dir * (model::ARROW_HALF - 0.04),
            Quat::from_rotation_arc(Vec3::NEG_Z, dir),
        );
        let body = self.props[a].body;
        let moving = struck.is_some_and(|i| self.world.bodies[self.props[i].body].is_dynamic());
        if moving {
            // Loose things are knocked (above); the arrow falls off.
            self.props[a].arrow = None;
            let b = &mut self.world.bodies[body];
            b.set_body_type(RigidBodyType::Dynamic, true);
            b.set_position(to_r(sunk), true);
            b.set_linvel(rv(-0.1 * v), true);
            self.world.colliders[self.props[a].collider].set_collision_groups(prop_groups(true));
            return;
        }
        self.props[a].arrow = Some(Arrow::Stuck);
        self.world.bodies[body].set_position(to_r(sunk), true);
        self.world.colliders[self.props[a].collider].set_collision_groups(prop_groups(true));
    }

    /// Balloon `b` pops: gone a while, counted from the stand.
    pub(super) fn pop_balloon(&mut self, b: usize) {
        let d = (self.prop_pose(b).position - room::ARCHERY_SPOT).length();
        self.hide(b);
        self.popped.push((b, self.time()));
        self.archery.pops.push(d);
        self.events.push(Event::Pop {
            balloon: b,
            distance: d,
        });
    }

    /// Where balloon `k` (of `room::BALLOONS`) is at time `t`.
    pub fn balloon_at(k: usize, t: f32) -> Vec3 {
        let (out, up, speed) = room::BALLOONS[k];
        let s = room::BALLOON_SPAN;
        let phase = 1.7 * k as f32;
        Vec3::new(
            room::ARCHERY_SPOT.x + s * (phase + speed * t / s).sin(),
            up + 0.25 * (0.8 * t + phase).sin(),
            room::ARCHERY_SPOT.z + out,
        )
    }

    /// Where balloon prop `i`, the `k`th balloon, floats at time `t`: on
    /// the playground's paths, or (a level of a game's own) bobbing where
    /// the level put it.
    fn balloon_place(&self, i: usize, k: usize, t: f32) -> Vec3 {
        if self.playground {
            Self::balloon_at(k, t)
        } else {
            self.float_home(i, t) + Vec3::Y * 0.06 * (0.8 * t + 1.7 * k as f32).sin()
        }
    }

    /// The balloons drift, and (the playground's) come back a while after
    /// they pop; a game's own stay popped until it puts them back.
    fn balloons(&mut self, dt: f32) {
        let now = self.time() + dt;
        let back: Vec<usize> = self
            .popped
            .iter()
            .filter(|&&(_, t)| self.playground && now - t >= BALLOON_BACK)
            .map(|&(b, _)| b)
            .collect();
        let playground = self.playground;
        self.popped
            .retain(|&(_, t)| !playground || now - t < BALLOON_BACK);
        let mut k = 0;
        for i in 0..self.props.len() {
            if !self.is(i, Model::Balloon) {
                continue;
            }
            let at = Pose::at(self.balloon_place(i, k, now));
            k += 1;
            if back.contains(&i) {
                let p = &mut self.props[i];
                p.stashed = false;
                p.last_world_pos = None;
                self.world.bodies[p.body].set_position(to_r(at), true);
                self.world.colliders[p.collider].set_collision_groups(prop_groups(true));
                self.events.push(Event::BalloonBack { balloon: i });
            }
            if !self.props[i].stashed {
                self.world.bodies[self.props[i].body].set_next_kinematic_position(to_r(at));
            }
        }
    }

    /// Balloons fly on their paths, not on physics.
    pub(super) fn balloons_start(&mut self) {
        let now = self.time();
        let mut k = 0;
        for i in 0..self.props.len() {
            if !self.is(i, Model::Balloon) {
                continue;
            }
            let at = self.balloon_place(i, k, now);
            k += 1;
            // A game's balloon that starts out of sight waits to be shown.
            if !self.playground && self.props[i].spawn.stashed {
                continue;
            }
            self.float_balloon(i, at);
        }
        self.popped.clear();
    }

    /// Balloon `i` in the world at `at`, on its path from here on.
    pub(super) fn float_balloon(&mut self, i: usize, at: Vec3) {
        let p = &mut self.props[i];
        p.stashed = false;
        let b = &mut self.world.bodies[p.body];
        b.set_body_type(RigidBodyType::KinematicPositionBased, true);
        b.set_position(to_r(Pose::at(at)), true);
        self.world.colliders[p.collider].set_collision_groups(prop_groups(true));
    }
}
