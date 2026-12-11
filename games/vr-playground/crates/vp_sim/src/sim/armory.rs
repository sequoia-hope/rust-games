//! Station 8, the armory: a pistol and its reload loop, the backpack and
//! the wrist pockets.
//!
//! **The pistol** snaps into a pistol grip. The trigger fires the round in
//! the chamber (a ray from the muzzle that pushes what it hits) and the
//! next comes up from the magazine; after the last, the slide locks back.
//! The holding hand's face button (A, or X on the left) drops the
//! magazine. A magazine held in the other hand, its top brought to the
//! foot of the grip, seats itself (and chambers a round if the slide was
//! locked back). The other hand closed on the back of the slide racks it:
//! pulled back most of its travel, it chambers a round.
//!
//! **The backpack**: let go of a magazine or a box of rounds over the
//! shoulder (behind the head) and its rounds go in; close the hand there
//! and a loaded magazine comes out, while there are rounds.
//!
//! **Wrist pockets**: let go of a small thing at the back of the other
//! wrist and it rides there until taken again.

use super::*;

/// Rounds in the backpack to start with.
pub const BACKPACK_START: u32 = 20;
/// The front of the part of the slide a hand racks by, in the pistol's
/// frame: its rear half (ahead of it, a hand takes the pistol by the
/// barrel to pass it over).
const RACK_FRONT_Z: f32 = -0.05;
/// How near the back of a wrist a thing is let go of to pocket it, m.
const POCKET_REACH: f32 = 0.12;
/// How much of the way to its controller a steadied pistol's hand goes
/// each step.
const STEADY: f32 = 0.2;

/// A wrist pocket in its hand's frame: on the back of the wrist, a thing
/// in it lying along the forearm.
fn pocket() -> Pose {
    Pose::new(
        Vec3::new(0.0, 0.05, 0.12),
        Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
    )
}

/// The holsters, as places in [`Prop::pocket`] after the two wrists'.
pub(super) const HIP: usize = 2;
/// How fast the body turns to follow the head, 1/s.
const BODY_FOLLOW: f32 = 1.5;

/// A holster's pose on the body (`hip`: [`crate::LEFT`] or
/// [`crate::RIGHT`]): at the side, a little below the waist, the pistol's
/// muzzle down and its grip to the back, where the hand drops onto it.
pub fn holster(head: Vec3, body_yaw: f32, hip: usize) -> Pose {
    let side = if hip == crate::RIGHT { 1.0 } else { -1.0 };
    let body = Pose::new(
        Vec3::new(head.x, (head.y - 0.68).max(0.35), head.z),
        crate::facing(body_yaw),
    );
    body.then(Pose::new(
        Vec3::new(side * 0.21, 0.0, 0.04),
        Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
    ))
}

/// A pistol's state.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Gun {
    pub chambered: bool,
    pub locked_back: bool,
    /// How far the slide is back, m.
    pub slide: f32,
    pub mag: Option<usize>,
}

/// Where an empty hand is that closing it would use: a tick on the way in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cue {
    Rack,
    Backpack,
}

/// A hand steadying a pistol another holds: where it is on the pistol.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Support {
    pub gun: usize,
    pub hand: Pose,
}

/// A hand racking a pistol's slide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Rack {
    pub gun: usize,
    /// The controller's place along the pistol (its +Z) when it took hold.
    start: f32,
    cycled: bool,
}

impl Sim {
    /// Rounds in the backpack.
    pub fn backpack(&self) -> u32 {
        self.backpack
    }

    /// What is in hand `h`'s wrist pocket.
    pub fn pocket_of(&self, h: usize) -> Option<usize> {
        (0..self.props.len()).find(|&i| self.props[i].pocket == Some(h))
    }

    /// The magazine seated in pistol `gun`.
    pub fn magazine_in(&self, gun: usize) -> Option<usize> {
        self.props[gun].gun.and_then(|g| g.mag)
    }

    pub fn chambered(&self, gun: usize) -> bool {
        self.props[gun].gun.is_some_and(|g| g.chambered)
    }

    pub fn is_stashed(&self, i: usize) -> bool {
        self.props[i].stashed
    }

    /// Rounds in a prop: a magazine's or a box's; a pistol's magazine's
    /// plus the chambered one.
    pub(super) fn rounds_in(&self, i: usize) -> u32 {
        match self.props[i].gun {
            Some(g) => g.mag.map_or(0, |m| self.props[m].rounds) + g.chambered as u32,
            None => self.props[i].rounds,
        }
    }

    /// Where a seated magazine or a pocketed thing is drawn: with what
    /// carries it, as drawn.
    pub(super) fn carried_pose(&self, drawn: &[Pose], i: usize) -> Option<Pose> {
        let p = &self.props[i];
        if let Some(g) = p.seated {
            return Some(drawn[g].then(model::magazine_seat()));
        }
        let h = p.pocket?;
        if h >= HIP {
            return Some(self.holster_pose(h - HIP));
        }
        Some(drawn[self.props.len() + h].then(pocket()))
    }

    /// Where the holster on hip `hip` is now.
    pub fn holster_pose(&self, hip: usize) -> Pose {
        holster(self.head.position, self.body_yaw, hip)
    }

    /// The pistol in the holster on hip `hip`.
    pub fn holstered(&self, hip: usize) -> Option<usize> {
        (0..self.props.len()).find(|&i| self.props[i].pocket == Some(HIP + hip))
    }

    /// The body turns after the head, slowly; at the start it faces where
    /// the head does.
    pub(super) fn follow_body(&mut self, dt: f32, snap: bool) {
        let yaw = self.head.yaw();
        let d = wrap(yaw - self.body_yaw);
        self.body_yaw = if snap {
            yaw
        } else {
            wrap(self.body_yaw + d * (1.0 - (-BODY_FOLLOW * dt).exp()))
        };
    }

    /// Puts prop `i` in the backpack: out of the world.
    pub(super) fn hide(&mut self, i: usize) {
        let last_pos = self.prop_pose(i).position;
        self.detach_prop_from_hands(i);
        self.remove_pull_ropes_for_target(i);
        let p = &mut self.props[i];
        p.last_world_pos = Some(last_pos);
        p.stashed = true;
        p.pocket = None;
        p.tucked = None;
        p.seated = None;
        p.hands_off_until = 0;
        let away = Vec3::new(0.3 * i as f32, -30.0, 0.0);
        let b = &mut self.world.bodies[p.body];
        b.set_body_type(RigidBodyType::KinematicPositionBased, true);
        b.set_position(to_r(Pose::at(away)), true);
        self.world.colliders[p.collider].set_collision_groups(InteractionGroups::none());
    }

    /// Takes prop `i` out of the world's collisions to ride on something
    /// (a pistol, a wrist).
    pub(super) fn ride(&mut self, i: usize) {
        let p = &mut self.props[i];
        p.hands_off_until = 0;
        self.world.bodies[p.body].set_body_type(RigidBodyType::KinematicPositionBased, true);
        self.world.colliders[p.collider].set_collision_groups(InteractionGroups::none());
    }

    /// Lets go of what hand `h` holds without a word: it is going on to
    /// something else.
    pub(super) fn hand_over(&mut self, h: usize) {
        if let Some(held) = self.hands[h].held.take() {
            if let Some(j) = held.joint {
                self.world.remove_impulse_joint(j);
            }
            self.props[held.prop].held_by = None;
        }
    }

    fn model_of(&self, i: usize) -> Option<Model> {
        match self.props[i].spawn.kind {
            PropKind::Model(m) => Some(m),
            _ => None,
        }
    }

    /// The pistol hand `h` holds.
    fn gun_in(&self, h: usize) -> Option<usize> {
        self.holding(h).filter(|&p| self.props[p].gun.is_some())
    }

    /// Where hand `h`'s controller puts its grab point.
    pub(super) fn reach_of(&self, h: usize) -> Option<Vec3> {
        self.hands[h].target.map(|t| t.apply(GRAB_POINT))
    }

    /// Whether hand `h` is over the shoulder: behind the head, about its
    /// height.
    pub(super) fn in_backpack(&self, h: usize) -> bool {
        let Some(at) = self.reach_of(h) else {
            return false;
        };
        let head = Pose::new(self.head.position, crate::facing(self.head.yaw()));
        let l = head.inverse().apply(at);
        // From beside the ears back: a reach over the shoulder ends about
        // level with the eyes, not far behind them.
        l.z > -0.02 && l.y > -0.45 && l.y < 0.35 && l.x.abs() < 0.5
    }

    /// Whether a hand at `at` takes `gun`'s slide: above the grip and
    /// toward the back, near its rear.
    /// (The controllers bump long before the hands would touch, so it is
    /// generous: anywhere above the grip, near the slide's rear half, from
    /// any side.)
    fn at_slide(&self, gun: usize, at: Vec3) -> bool {
        let l = self.prop_pose(gun).inverse().apply(at);
        let front = Vec3::new(0.0, model::SLIDE_REAR.y, RACK_FRONT_Z);
        let along = ((l.z - front.z) / (model::SLIDE_REAR.z - front.z)).clamp(0.0, 1.0);
        let on = front.lerp(model::SLIDE_REAR, along);
        (l - on).length() < self.tuning.rack_reach && l.y > 0.02 && l.z > RACK_FRONT_Z - 0.03
    }

    /// Whether a hand at `at` takes `gun` by its barrel, ahead of the
    /// slide's rear half: to have it passed over.
    fn at_barrel(&self, gun: usize, at: Vec3) -> bool {
        let l = self.prop_pose(gun).inverse().apply(at);
        if l.z > RACK_FRONT_Z - 0.03 || l.y < 0.05 {
            return false;
        }
        let c = &self.world.colliders[self.props[gun].collider];
        c.shape().distance_to_point(c.position(), rv(at), true) < self.tuning.grab_radius + 0.03
    }

    /// What closing empty hand `h` would do where it is.
    fn cue_of(&self, h: usize) -> Option<Cue> {
        let hand = &self.hands[h];
        if hand.held.is_some() || hand.rack.is_some() || hand.support.is_some() {
            return None;
        }
        let at = self.reach_of(h)?;
        // Something else in reach (a magazine on the bench, one in the
        // wrist pocket) is what the hand is for: the slide's zone is wide.
        let other = hand.hover.is_some_and(|p| self.props[p].gun.is_none());
        if !other && self.gun_in(1 - h).is_some_and(|g| self.at_slide(g, at)) {
            return Some(Cue::Rack);
        }
        self.in_backpack(h).then_some(Cue::Backpack)
    }

    /// Before the hands grab: a hand closing on a held pistol's slide racks
    /// it, and one closing over the shoulder pulls a magazine out of the
    /// backpack.
    pub(super) fn before_hands(&mut self) {
        for h in 0..2 {
            let cue = self.cue_of(h);
            if cue.is_some() && cue != self.hands[h].cue {
                self.hands[h].buzz = self.hands[h].buzz.max(0.25);
            }
            let was = self.hands[h].cue;
            self.hands[h].cue = cue;
            let hand = &self.hands[h];
            // A hand already closed (it just seated a magazine, say) takes
            // the slide too, as it comes onto it.
            let onto_slide = hand.closed && cue == Some(Cue::Rack) && was != Some(Cue::Rack);
            if !(hand.pressed || onto_slide)
                || hand.held.is_some()
                || hand.rack.is_some()
                || self.drawing(h)
            {
                continue;
            }
            let Some(at) = self.reach_of(h) else { continue };
            if let Some(gun) = self.gun_in(1 - h) {
                let pose = self.prop_pose(gun);
                if self.hands[h].cue == Some(Cue::Rack) {
                    let slide = self.props[gun].gun.expect("a pistol").slide;
                    let pull = self.tuning.rack_pull.min(model::SLIDE_TRAVEL);
                    self.hands[h].rack = Some(Rack {
                        gun,
                        start: pose.inverse().apply(at).z - slide * pull / model::SLIDE_TRAVEL,
                        cycled: false,
                    });
                    self.hands[h].pressed = false;
                    self.hands[h].buzz = self.hands[h].buzz.max(0.3);
                    self.gun_hands(gun);
                    continue;
                }
                if !self.hands[h].pressed {
                    continue;
                }
                // By the barrel: passed over to this hand.
                if self.at_barrel(gun, at) {
                    self.hands[h].pressed = false;
                    self.grab(h, gun, false);
                    continue;
                }
                // Anywhere else on it: the second hand steadies it.
                let c = &self.world.colliders[self.props[gun].collider];
                let d = c.shape().distance_to_point(c.position(), rv(at), true);
                if d < self.tuning.grab_radius {
                    let hand = self.hand_pose(h);
                    self.hands[h].support = Some(Support {
                        gun,
                        hand: pose.inverse().then(hand),
                    });
                    self.hands[h].pressed = false;
                    self.hands[h].buzz = self.hands[h].buzz.max(0.3);
                    self.gun_hands(gun);
                    continue;
                }
            }
            if self.in_backpack(h) {
                self.hands[h].pressed = false;
                if !self.draw_from_quiver(h, at) {
                    self.unstash(h, at);
                }
            }
        }
    }

    /// A loaded magazine out of the backpack into hand `h`.
    fn unstash(&mut self, h: usize, at: Vec3) {
        let spare = (0..self.props.len())
            .find(|&i| self.props[i].stashed && self.model_of(i) == Some(Model::Magazine));
        let Some(m) = spare.filter(|_| self.backpack > 0) else {
            self.events.push(Event::BackpackEmpty { hand: h });
            return;
        };
        let rounds = self.backpack.min(model::MAGAZINE_ROUNDS);
        self.backpack -= rounds;
        let p = &mut self.props[m];
        p.stashed = false;
        p.rounds = rounds;
        let b = &mut self.world.bodies[p.body];
        b.set_body_type(RigidBodyType::Dynamic, true);
        b.set_position(to_r(Pose::at(at)), true);
        self.world.colliders[p.collider].set_collision_groups(prop_groups(true));
        self.grab(h, m, true);
        self.events.push(Event::Unstash {
            prop: m,
            rounds,
            left: self.backpack,
        });
    }

    /// After hand `h` let go of prop `p`: over the shoulder, into the
    /// backpack; at the back of the other wrist, into its pocket.
    pub(super) fn put_away(&mut self, h: usize, p: usize) {
        if self.model_of(p) == Some(Model::Pistol) {
            let at = self.prop_pose(p).position;
            let hip = [crate::LEFT, crate::RIGHT]
                .into_iter()
                .filter(|&k| self.holstered(k).is_none())
                .map(|k| (k, (self.holster_pose(k).position - at).length()))
                .filter(|&(_, d)| d < self.tuning.holster_reach)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((hip, _)) = hip {
                self.props[p].pocket = Some(HIP + hip);
                self.ride(p);
                self.hands[h].buzz = self.hands[h].buzz.max(0.5);
                self.events.push(Event::Holster { prop: p, hip });
            }
            return;
        }
        if !self.model_of(p).is_some_and(Model::pocketable) {
            return;
        }
        if self.in_backpack(h) {
            let rounds = self.props[p].rounds;
            self.backpack += rounds;
            if self.model_of(p) == Some(Model::Magazine) {
                self.props[p].rounds = 0;
            }
            self.hide(p);
            self.events.push(Event::Stash {
                prop: p,
                rounds: self.backpack,
            });
            return;
        }
        let other = 1 - h;
        if self.hands[other].target.is_none() || self.pocket_of(other).is_some() {
            return;
        }
        let spot = self.hand_pose(other).apply(pocket().position);
        if (self.prop_pose(p).position - spot).length() < POCKET_REACH {
            self.props[p].pocket = Some(other);
            self.ride(p);
            self.hands[other].buzz = self.hands[other].buzz.max(0.3);
            self.events.push(Event::Pocket {
                prop: p,
                hand: other,
            });
        }
    }

    /// The pistols in hand: racking, the trigger, the magazine's button,
    /// seating a magazine, the slide springing back.
    /// Whether the hands pass through a pistol: while one racks or steadies
    /// it.
    fn gun_hands(&mut self, gun: usize) {
        let busy = self.hands.iter().any(|h| {
            h.rack.is_some_and(|r| r.gun == gun) || h.support.is_some_and(|s| s.gun == gun)
        });
        let c = self.props[gun].collider;
        self.world.colliders[c].set_collision_groups(prop_groups(!busy));
    }

    /// A steadying hand lets go when it opens or the pistol leaves the
    /// other hand; the hand holding a steadied pistol is smoothed (each
    /// step a part of the way to its controller), so the aim holds still.
    pub(super) fn steady(&mut self) {
        for h in 0..2 {
            let Some(sup) = self.hands[h].support else {
                continue;
            };
            let held = self.props[sup.gun].held_by.is_some_and(|g| g != h);
            if !held || !self.hands[h].closed || self.hands[h].target.is_none() {
                self.hands[h].support = None;
                self.gun_hands(sup.gun);
            }
        }
        for h in 0..2 {
            let steadied = self
                .gun_in(h)
                .is_some_and(|g| self.hands[1 - h].support.is_some_and(|s| s.gun == g));
            let hand = &mut self.hands[h];
            match (steadied, hand.target) {
                (true, Some(raw)) => {
                    let kept = hand.steady.unwrap_or(raw).lerp(raw, STEADY);
                    hand.steady = Some(kept);
                    hand.target = Some(kept);
                }
                _ => hand.steady = None,
            }
        }
    }

    pub(super) fn armory(&mut self) {
        let dt = self.tuning.dt();
        for h in 0..2 {
            self.racking(h);
        }
        for h in 0..2 {
            let Some(gun) = self.gun_in(h) else { continue };
            let hand = &mut self.hands[h];
            let pull = hand.trigger >= 0.75 && !hand.trigger_pulled;
            if hand.trigger >= 0.75 {
                hand.trigger_pulled = true;
            } else if hand.trigger < 0.4 {
                hand.trigger_pulled = false;
            }
            if pull {
                self.fire(h, gun);
            }
            if self.hands[h].button_pressed {
                self.eject(gun);
            }
            if self.props[gun].gun.expect("a pistol").mag.is_none() {
                self.seat_from(gun, 1 - h);
            }
        }
        let racked: Vec<usize> = self
            .hands
            .iter()
            .filter_map(|h| h.rack.map(|r| r.gun))
            .collect();
        for (i, p) in self.props.iter_mut().enumerate() {
            let Some(g) = &mut p.gun else { continue };
            if g.locked_back {
                g.slide = model::SLIDE_TRAVEL;
            } else if !racked.contains(&i) {
                g.slide = (g.slide - 2.0 * dt).max(0.0);
            }
        }
        // A hand that takes a pistol with its trigger held doesn't fire
        // until it lets the trigger go.
        for h in 0..2 {
            let harpoon = self
                .holding(h)
                .is_some_and(|p| self.model_of(p) == Some(Model::Harpoon));
            if self.gun_in(h).is_none() && !harpoon {
                let hand = &mut self.hands[h];
                hand.trigger_pulled = hand.trigger >= 0.4;
            }
        }
    }

    fn racking(&mut self, h: usize) {
        let Some(r) = self.hands[h].rack else { return };
        let held = self.props[r.gun].held_by.is_some_and(|g| g != h);
        let at = self.reach_of(h);
        let (Some(at), true, true) = (at, held, self.hands[h].closed) else {
            self.hands[h].rack = None;
            self.gun_hands(r.gun);
            return;
        };
        let along = self.prop_pose(r.gun).inverse().apply(at).z;
        let pull = self.tuning.rack_pull.min(model::SLIDE_TRAVEL);
        // Pushed forward past where it took hold: the pull counts from
        // there (wherever the hand came on, a pull back racks it).
        let mut r = r;
        if along < r.start {
            r.start = along;
        }
        // Drawn back the whole way by the time the pull counts.
        let x = ((along - r.start) * model::SLIDE_TRAVEL / pull).clamp(0.0, model::SLIDE_TRAVEL);
        let mut rack = r;
        if x >= model::SLIDE_TRAVEL - 1e-4 && !r.cycled {
            rack.cycled = true;
            self.cycle(r.gun);
            // Both hands feel it go home.
            self.hands[h].buzz = self.hands[h].buzz.max(0.8);
            if let Some(holder) = self.props[r.gun].held_by {
                self.hands[holder].buzz = self.hands[holder].buzz.max(0.6);
            }
        } else if x < 0.3 * model::SLIDE_TRAVEL {
            rack.cycled = false;
        }
        self.hands[h].rack = Some(rack);
        let g = self.props[r.gun].gun.as_mut().expect("a pistol");
        g.locked_back = false;
        g.slide = x;
    }

    /// The slide all the way back and home: out with the chambered round,
    /// in with the next.
    fn cycle(&mut self, gun: usize) {
        let mut g = self.props[gun].gun.expect("a pistol");
        g.chambered = false;
        if let Some(m) = g.mag
            && self.props[m].rounds > 0
        {
            self.props[m].rounds -= 1;
            g.chambered = true;
        }
        self.props[gun].gun = Some(g);
        self.events.push(Event::Chamber {
            gun,
            chambered: g.chambered,
        });
    }

    fn fire(&mut self, h: usize, gun: usize) {
        let mut g = self.props[gun].gun.expect("a pistol");
        if !g.chambered {
            self.hands[h].buzz = self.hands[h].buzz.max(0.1);
            self.events.push(Event::DryFire { gun });
            return;
        }
        let pose = self.prop_pose(gun);
        let from = pose.apply(model::MUZZLE);
        let dir = pose.rotation * Vec3::NEG_Z;
        let (struck, distance) = self.bullet(from, dir, Some(self.props[gun].collider));
        g.chambered = false;
        g.slide = model::SLIDE_TRAVEL;
        let empty = match g.mag {
            Some(m) if self.props[m].rounds > 0 => {
                self.props[m].rounds -= 1;
                g.chambered = true;
                false
            }
            _ => true,
        };
        g.locked_back = empty;
        self.props[gun].gun = Some(g);
        self.hands[h].buzz = 1.0;
        self.events.push(Event::Shot {
            hand: h,
            gun,
            hit: struck,
            distance,
        });
        if empty {
            self.events.push(Event::Empty { gun });
        }
    }

    /// A bullet from `from` along `dir` (missing `exclude`, the pistol
    /// itself): what it struck and how far it went. Drones, then props and
    /// the room; every hit an [`Sim::impact`].
    pub(super) fn bullet(
        &mut self,
        from: Vec3,
        dir: Vec3,
        exclude: Option<ColliderHandle>,
    ) -> (Option<usize>, f32) {
        let mut filter = QueryFilter::new().groups(groups(Group::ALL, Group::ALL ^ G_HAND));
        if let Some(c) = exclude {
            filter = filter.exclude_collider(c);
        }
        let hit = self
            .world
            .cast_ray(&Ray::new(rv(from), rv(dir)), 80.0, true, filter);
        let mut struck = None;
        let mut distance = 80.0;
        if let Some((c, toi)) = hit {
            distance = toi;
            struck = self.props.iter().position(|p| p.collider == c);
        }
        let drone_t = self.on_shot_drones(from, dir, distance);
        if let Some(dt) = drone_t {
            distance = dt;
            struck = None;
        } else if let Some(i) = struck {
            self.on_shot_destruct(from, dir, Some(i), from + dir * distance);
        }
        if hit.is_some() || drone_t.is_some() {
            self.impact(
                HitKind::Bullet,
                from + dir * distance,
                dir,
                impact::BULLET_KNOCK,
                struck,
            );
        }
        self.on_shot(from, dir, struck);
        (struck, distance)
    }

    /// Drops the magazine out of the pistol.
    fn eject(&mut self, gun: usize) {
        let Some(m) = self.props[gun].gun.and_then(|g| g.mag) else {
            return;
        };
        if let Some(g) = &mut self.props[gun].gun {
            g.mag = None;
        }
        let pose = self.prop_pose(gun);
        let seat = pose.then(model::magazine_seat());
        // Out of the grip's foot and down: the hands, and the pistol it
        // came out of, let it fall clear for a moment.
        let out = seat.rotation * Vec3::NEG_Y;
        let v = self.prop_velocity(gun)
            + out * self.tuning.eject_push
            + Vec3::NEG_Y * 0.5 * self.tuning.eject_push;
        let p = &mut self.props[m];
        p.seated = None;
        p.hands_off_until =
            self.steps + (self.tuning.eject_hands_off * self.tuning.physics_hz) as u64;
        let b = &mut self.world.bodies[p.body];
        b.set_body_type(RigidBodyType::Dynamic, true);
        b.set_position(
            to_r(Pose::new(seat.position + out * 0.03, seat.rotation)),
            true,
        );
        b.set_linvel(rv(v), true);
        b.set_angvel(Vector::ZERO, true);
        self.world.colliders[p.collider].set_collision_groups(groups(G_PROP, G_WORLD | G_BUTTON));
        if let Some(h) = self.props[gun].held_by {
            self.hands[h].buzz = self.hands[h].buzz.max(0.4);
        }
        self.events.push(Event::Eject { gun, mag: m });
    }

    /// Seats the magazine hand `h` holds in `gun` if its top is at the
    /// well's mouth, pointing in.
    fn seat_from(&mut self, gun: usize, h: usize) {
        let Some(m) = self.holding(h) else { return };
        if self.model_of(m) != Some(Model::Magazine) {
            return;
        }
        let pose = self.prop_pose(gun);
        let (mouth, way) = model::magazine_well();
        let (mouth, way) = (pose.apply(mouth), pose.rotation * way);
        let mag = self.prop_pose(m);
        let top = mag.apply(Vec3::Y * model::MAGAZINE_HALF.y);
        let up = mag.rotation * Vec3::Y;
        if (top - mouth).length() > self.tuning.seat_reach || up.dot(way) < self.tuning.seat_align {
            return;
        }
        self.hand_over(h);
        self.props[m].seated = Some(gun);
        self.ride(m);
        let mut g = self.props[gun].gun.expect("a pistol");
        g.mag = Some(m);
        self.props[gun].gun = Some(g);
        self.hands[h].buzz = self.hands[h].buzz.max(0.5);
        if let Some(holder) = self.props[gun].held_by {
            self.hands[holder].buzz = self.hands[holder].buzz.max(0.4);
        }
        self.events.push(Event::Seat { gun, mag: m });
        // Seated with the slide locked back: it runs home on a round.
        if g.locked_back && self.props[m].rounds > 0 {
            if let Some(g) = &mut self.props[gun].gun {
                g.locked_back = false;
            }
            self.cycle(gun);
        }
    }

    /// Things riding on a pistol or a wrist go with it.
    pub(super) fn carry(&mut self) {
        let n = self.props.len();
        for i in 0..n {
            let p = &self.props[i];
            let to = if let Some(g) = p.seated {
                to_g(self.world.bodies[self.props[g].body].position()).then(model::magazine_seat())
            } else if let Some((h, local)) = p.tucked {
                to_g(self.world.bodies[self.hands[h].body].position()).then(local)
            } else if let Some(h) = p.pocket {
                if h >= HIP {
                    self.holster_pose(h - HIP)
                } else {
                    to_g(self.world.bodies[self.hands[h].body].position()).then(pocket())
                }
            } else {
                continue;
            };
            self.world.bodies[p.body].set_next_kinematic_position(to_r(to));
        }
    }
}
