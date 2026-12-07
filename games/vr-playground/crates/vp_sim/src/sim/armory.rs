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
/// How near a hand closes to the slide's rear to rack it (the controllers
/// bump long before the hands would touch, so it is generous), and a
/// magazine's top to the well's mouth to seat, m.
const RACK_REACH: f32 = 0.13;
const SEAT_REACH: f32 = 0.05;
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
    gun: usize,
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
        Some(drawn[self.props.len() + h].then(pocket()))
    }

    /// Puts prop `i` in the backpack: out of the world.
    pub(super) fn hide(&mut self, i: usize) {
        let p = &mut self.props[i];
        p.stashed = true;
        p.pocket = None;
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
    fn at_slide(&self, gun: usize, at: Vec3) -> bool {
        let l = self.prop_pose(gun).inverse().apply(at);
        (l - model::SLIDE_REAR).length() < RACK_REACH
            && l.y > 0.03
            && l.z > model::SLIDE_REAR.z - 0.05
    }

    /// What closing empty hand `h` would do where it is.
    fn cue_of(&self, h: usize) -> Option<Cue> {
        let hand = &self.hands[h];
        if hand.held.is_some() || hand.rack.is_some() || hand.support.is_some() {
            return None;
        }
        let at = self.reach_of(h)?;
        if self.gun_in(1 - h).is_some_and(|g| self.at_slide(g, at)) {
            return Some(Cue::Rack);
        }
        self.in_backpack(h).then_some(Cue::Backpack)
    }

    /// The armory's pistols with a magazine in and a round chambered, the
    /// magazine a spare from the backpack's.
    pub(super) fn load_pistols(&mut self) {
        for gun in self.props_of(room::ARMORY) {
            if self.props[gun].gun.is_none() {
                continue;
            }
            let spare = self
                .props_of(room::ARMORY)
                .into_iter()
                .find(|&i| self.props[i].stashed && self.model_of(i) == Some(Model::Magazine));
            let Some(m) = spare else { return };
            let p = &mut self.props[m];
            p.stashed = false;
            p.rounds = model::MAGAZINE_ROUNDS - 1;
            p.seated = Some(gun);
            self.ride(m);
            let at = self.prop_pose(gun).then(model::magazine_seat());
            self.world.bodies[self.props[m].body].set_position(to_r(at), true);
            self.props[gun].gun = Some(Gun {
                chambered: true,
                mag: Some(m),
                ..Gun::default()
            });
        }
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
            self.hands[h].cue = cue;
            let hand = &self.hands[h];
            if !hand.pressed || hand.held.is_some() || hand.rack.is_some() || self.drawing(h) {
                continue;
            }
            let Some(at) = self.reach_of(h) else { continue };
            if let Some(gun) = self.gun_in(1 - h) {
                let pose = self.prop_pose(gun);
                if self.at_slide(gun, at) {
                    let slide = self.props[gun].gun.expect("a pistol").slide;
                    self.hands[h].rack = Some(Rack {
                        gun,
                        start: pose.inverse().apply(at).z - slide,
                        cycled: false,
                    });
                    self.hands[h].pressed = false;
                    self.hands[h].buzz = self.hands[h].buzz.max(0.3);
                    self.gun_hands(gun);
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
        let x = (along - r.start).clamp(0.0, model::SLIDE_TRAVEL);
        let mut rack = r;
        if x >= 0.85 * model::SLIDE_TRAVEL && !r.cycled {
            rack.cycled = true;
            self.cycle(r.gun);
            self.hands[h].buzz = self.hands[h].buzz.max(0.5);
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
        let filter = QueryFilter::new()
            .groups(groups(Group::ALL, Group::ALL ^ G_HAND))
            .exclude_collider(self.props[gun].collider);
        let hit = self
            .world
            .cast_ray(&Ray::new(rv(from), rv(dir)), 80.0, true, filter);
        let mut struck = None;
        let mut distance = 80.0;
        if let Some((c, toi)) = hit {
            distance = toi;
            let at = from + dir * toi;
            if let Some(i) = self.props.iter().position(|p| p.collider == c) {
                struck = Some(i);
                let b = &mut self.world.bodies[self.props[i].body];
                if b.is_dynamic() {
                    b.apply_impulse_at_point(rv(dir * 1.5), rv(at), true);
                }
            }
        }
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
        self.on_shot(from, dir, struck);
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

    /// Drops the magazine out of the pistol.
    fn eject(&mut self, gun: usize) {
        let Some(m) = self.props[gun].gun.and_then(|g| g.mag) else {
            return;
        };
        if let Some(g) = &mut self.props[gun].gun {
            g.mag = None;
        }
        let pose = self.prop_pose(gun);
        let v = self.prop_velocity(gun) + pose.rotation * Vec3::new(0.0, -1.2, 0.0);
        let p = &mut self.props[m];
        p.seated = None;
        p.hands_off_until = self.steps + (0.3 * self.tuning.physics_hz) as u64;
        let b = &mut self.world.bodies[p.body];
        b.set_body_type(RigidBodyType::Dynamic, true);
        b.set_position(to_r(pose.then(model::magazine_seat())), true);
        b.set_linvel(rv(v), true);
        self.world.colliders[p.collider].set_collision_groups(prop_groups(false));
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
        if (top - mouth).length() > SEAT_REACH || up.dot(way) < 0.6 {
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
            } else if let Some(h) = p.pocket {
                to_g(self.world.bodies[self.hands[h].body].position()).then(pocket())
            } else {
                continue;
            };
            self.world.bodies[p.body].set_next_kinematic_position(to_r(to));
        }
    }
}
