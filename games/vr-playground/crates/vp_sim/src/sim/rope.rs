//! Rope arrows, hand-over-hand rope pulling, drawbridge lowering, and ziplines.

use super::*;

/// Number of sample points along every rendered rope / zipline curve.
const ROPE_CURVE_POINTS: usize = 12;
/// Maximum distance from `end_post` for a rope arrow hit to rig a zipline, m.
const ZIPLINE_HIT_RADIUS: f32 = 0.85;
/// Maximum distance from `start_post` when loosing a rope arrow to rig a zipline, m.
const ZIPLINE_LOOSE_RADIUS: f32 = 6.0;
/// Reach radius for grabbing a rope tail end with a closed empty hand, m.
const ROPE_GRAB_RADIUS: f32 = 0.30;
/// Pull distance accumulated per `Event::RopePull` stroke, m.
const ROPE_PULL_STROKE: f32 = 0.12;
/// Minimum allowed rope length after pulling, m.
const ROPE_MIN_LEN: f32 = 0.30;
/// Drawbridge hinge angle lowered per metre of rope pull (0.45 rad / 0.25 m).
const DRAWBRIDGE_RAD_PER_M: f32 = 0.45 / 0.25;
/// Angle threshold below which a drawbridge snaps flat and latches, rad.
const DRAWBRIDGE_LATCH_EPS: f32 = 0.06;
/// Maximum palm distance from a rigged zipline segment to grab and ride, m.
const ZIPLINE_GRAB_RADIUS: f32 = 0.40;
/// Cooldown after emitting `Event::ZiplineStart` so one grab emits once, s.
const ZIPLINE_COOLDOWN: f32 = 2.0;

/// Visual description of a live rope or zipline curve.
#[derive(Clone, Debug, PartialEq)]
pub struct RopeView {
    pub points: Vec<Vec3>,
    pub taut: bool,
    pub tail: Option<Vec3>,
    pub is_zipline: bool,
}

#[derive(Clone, Copy, Debug)]
struct FlyingRope {
    arrow: usize,
    bow: usize,
    origin: Vec3,
}

#[derive(Clone, Copy, Debug)]
enum RopeAnchor {
    Prop { prop: usize, local: Vec3 },
    World(Vec3),
}

#[derive(Clone, Copy, Debug)]
struct RopeGrab {
    hand: usize,
    last_palm: Vec3,
    stroke_accum: f32,
}

#[derive(Clone, Copy, Debug)]
struct PullRope {
    arrow: usize,
    anchor: RopeAnchor,
    tail_pos: Vec3,
    home_tail: Vec3,
    rope_len: f32,
    grabber: Option<RopeGrab>,
    joint: Option<ImpulseJointHandle>,
    station: usize,
}

#[derive(Clone, Copy, Debug)]
struct Zipline {
    start_post: Vec3,
    end_post: Vec3,
    rigged: bool,
    cooldown: f32,
}

#[derive(Clone, Debug, Default)]
pub(super) struct RopeState {
    flying: Vec<FlyingRope>,
    pull_ropes: Vec<PullRope>,
    ziplines: Vec<Zipline>,
}

fn rope_curve(a: Vec3, b: Vec3, sag: f32) -> Vec<Vec3> {
    (0..ROPE_CURVE_POINTS)
        .map(|k| {
            let t = k as f32 / (ROPE_CURVE_POINTS - 1) as f32;
            let p = a.lerp(b, t);
            let drop = 4.0 * t * (1.0 - t) * sag;
            p - Vec3::Y * drop
        })
        .collect()
}

fn point_segment_dist(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_squared();
    if len_sq < 1e-8 {
        return (p - a).length();
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    (p - (a + ab * t)).length()
}

impl Sim {
    /// Registers a zipline span between `start_post` and `end_post`, returning
    /// its zipline index.
    pub fn register_zipline_posts(&mut self, start_post: Vec3, end_post: Vec3) -> usize {
        let idx = self.rope.ziplines.len();
        self.rope.ziplines.push(Zipline {
            start_post,
            end_post,
            rigged: false,
            cooldown: 0.0,
        });
        idx
    }

    /// Whether zipline `idx` has been rigged by a rope arrow.
    pub fn is_zipline_rigged(&self, idx: usize) -> bool {
        self.rope.ziplines.get(idx).is_some_and(|z| z.rigged)
    }

    /// Total count of active ropes (flying, attached pull ropes, and rigged ziplines).
    pub fn rope_count(&self) -> usize {
        self.rope.flying.len()
            + self.rope.pull_ropes.len()
            + self.rope.ziplines.iter().filter(|z| z.rigged).count()
    }

    /// Spawns an additional prop into the simulation (used by tests and bow-area
    /// setups when constructing `RopeArrow`, `Drawbridge`, `Kindling`, `Beacon`,
    /// `RopePost`, or loose targets).
    pub fn spawn_bow_prop(&mut self, spawn: PropSpawn) -> usize {
        let joint = spawn.kind.joint();
        let free = spawn.kind != PropKind::Orb && joint.is_none();
        let body = self.world.insert_body(
            RigidBodyBuilder::dynamic()
                .pose(to_r(spawn.pose()))
                .ccd_enabled(joint.is_none())
                .angular_damping(if joint.is_some() { 0.0 } else { 0.2 })
                .gravity_scale(if free { 1.0 } else { 0.0 })
                .can_sleep(free),
        );
        let collider = self.world.insert_collider(
            prop_collider(spawn.kind, false).collision_groups(prop_groups(true)),
            Some(body),
        );
        let fixture = joint.map(|j| {
            let zero = spawn.pose();
            let frame = Pose::new(j.anchor, Quat::from_rotation_arc(Vec3::X, j.axis));
            let mask = match j.motion {
                Motion::Hinge => JointAxesMask::LOCKED_REVOLUTE_AXES,
                Motion::Slide => JointAxesMask::LOCKED_PRISMATIC_AXES,
            };
            let rjoint = GenericJointBuilder::new(mask)
                .local_frame1(to_r(zero.then(frame)))
                .local_frame2(to_r(frame))
                .contacts_enabled(false);
            self.world.insert_impulse_joint(self.ground, body, rjoint);
            let f = Fixture {
                joint: j,
                anchor: zero.apply(j.anchor),
                axis: zero.rotation * j.axis,
                zero,
                x: j.start,
                latched: j.latch && j.start.abs() < 0.05,
                settled: None,
                tooth: 0,
                grasp: None,
            };
            self.world.bodies[body].set_position(to_r(f.pose_at(j.start)), false);
            f
        });
        let idx = self.props.len();
        self.props.push(Prop {
            spawn,
            body,
            collider,
            held_by: None,
            worn: false,
            crushed: false,
            crush: 0.0,
            flight: None,
            hands_off_until: 0,
            stroke: None,
            tip_gap: f32::INFINITY,
            fixture,
            rounds: match spawn.kind {
                PropKind::Model(m) => m.rounds(),
                _ => 0,
            },
            stashed: false,
            pocket: None,
            seated: None,
            gun: (spawn.kind == PropKind::Model(Model::Pistol)).then(armory::Gun::default),
            arrow: None,
            shot_at: 0,
            locked: false,
            last_world_pos: None,
        });
        if spawn.stashed {
            self.hide(idx);
        }
        self.prev = self.poses();
        idx
    }

    fn rope_anchor_pos(&self, anchor: RopeAnchor) -> Vec3 {
        match anchor {
            RopeAnchor::Prop { prop, local } => self.prop_pose(prop).apply(local),
            RopeAnchor::World(pos) => pos,
        }
    }

    fn default_tail_pos(&self, target_pos: Vec3) -> Vec3 {
        let head = self.head.position;
        let mut to_target = target_pos - head;
        to_target.y = 0.0;
        let dir = if to_target.length_squared() > 1e-4 {
            to_target.normalize()
        } else {
            crate::facing(self.head.yaw()) * Vec3::NEG_Z
        };
        Vec3::new(
            head.x + dir.x * 0.55,
            (head.y - 0.35).max(0.6),
            head.z + dir.z * 0.55,
        )
    }

    pub(super) fn remove_pull_rope_for_arrow(&mut self, arrow: usize) {
        let mut idx = 0;
        while idx < self.rope.pull_ropes.len() {
            if self.rope.pull_ropes[idx].arrow == arrow {
                let removed = self.rope.pull_ropes.remove(idx);
                if let Some(j) = removed.joint {
                    self.world.remove_impulse_joint(j);
                }
            } else {
                idx += 1;
            }
        }
    }

    /// Removes any pull ropes anchored to `target` prop and their Rapier joints.
    pub(super) fn remove_pull_ropes_for_target(&mut self, target: usize) {
        let mut idx = 0;
        while idx < self.rope.pull_ropes.len() {
            if matches!(
                self.rope.pull_ropes[idx].anchor,
                RopeAnchor::Prop { prop, .. } if prop == target
            ) {
                let removed = self.rope.pull_ropes.remove(idx);
                if let Some(j) = removed.joint {
                    self.world.remove_impulse_joint(j);
                }
            } else {
                idx += 1;
            }
        }
    }

    fn palm_on_zipline_start(palm: Vec3, start: Vec3, end: Vec3) -> bool {
        let seg = end - start;
        let len_sq = seg.length_squared();
        if len_sq < 1e-6 {
            return false;
        }
        let t = (palm - start).dot(seg) / len_sq;
        t <= 0.35 && point_segment_dist(palm, start, end) <= ZIPLINE_GRAB_RADIUS
    }

    /// True if both hands are currently closing at the launch end of an active zipline.
    pub(super) fn hands_at_zipline_start(&self) -> bool {
        let both_closed = self.hands[LEFT].closed
            && self.hands[RIGHT].closed
            && self.hands[LEFT].target.is_some()
            && self.hands[RIGHT].target.is_some();
        if !both_closed {
            return false;
        }
        let palm_l = self.palm(LEFT);
        let palm_r = self.palm(RIGHT);
        self.rope.ziplines.iter().any(|z| {
            z.rigged
                && z.cooldown <= 0.0
                && (self.head.position - z.start_post).length() <= 2.4
                && Self::palm_on_zipline_start(palm_l, z.start_post, z.end_post)
                && Self::palm_on_zipline_start(palm_r, z.start_post, z.end_post)
        })
    }

    pub(super) fn on_arrow_loose_rope(&mut self, arrow: usize, bow: usize) {
        if !self.is(arrow, Model::RopeArrow) {
            return;
        }
        self.rope.flying.retain(|f| f.arrow != arrow);
        self.remove_pull_rope_for_arrow(arrow);
        let origin = self.prop_pose(bow).position;
        self.rope.flying.push(FlyingRope { arrow, bow, origin });
    }

    pub(super) fn on_arrow_hit_rope(
        &mut self,
        arrow: usize,
        collider: ColliderHandle,
        struck: Option<usize>,
        at: Vec3,
    ) {
        if !self.is(arrow, Model::RopeArrow) {
            return;
        }
        let loose_origin = self
            .rope
            .flying
            .iter()
            .position(|f| f.arrow == arrow)
            .map(|i| self.rope.flying.remove(i).origin);
        let origin_for_check = loose_origin.unwrap_or(self.head.position);

        // (a) Check registered ziplines first.
        let mut matched_zipline = None;
        for (zipline_idx, z) in self.rope.ziplines.iter().enumerate() {
            let near_start = (origin_for_check - z.start_post).length() <= ZIPLINE_LOOSE_RADIUS;
            if !near_start {
                continue;
            }
            let hit_near_end = (at - z.end_post).length() <= ZIPLINE_HIT_RADIUS;
            let post_near_end = struck.is_some_and(|s| {
                self.is(s, Model::RopePost)
                    && (self.prop_pose(s).position - z.end_post).length() <= 1.2
            });
            if hit_near_end || post_near_end {
                matched_zipline = Some(zipline_idx);
                break;
            }
        }
        if let Some(zipline) = matched_zipline {
            if !self.rope.ziplines[zipline].rigged {
                self.rope.ziplines[zipline].rigged = true;
                self.events.push(Event::ZiplineRigged { zipline });
            }
            self.events.push(Event::RopeAttach {
                arrow,
                target: struck,
            });
            return;
        }

        // (b) Otherwise attach a pull rope to a Drawbridge, a loose dynamic prop,
        // or a static `Surface::RopeHold` collider (`user_data == 2`).
        let is_drawbridge = struck.is_some_and(|t| self.is(t, Model::Drawbridge));
        let is_dynamic_prop = struck.is_some_and(|t| {
            self.props[t].fixture.is_none() && self.world.bodies[self.props[t].body].is_dynamic()
        });
        let is_rope_hold = self
            .world
            .colliders
            .get(collider)
            .is_some_and(|c| c.user_data == 2);

        if !(is_drawbridge || is_dynamic_prop || is_rope_hold) {
            return;
        }

        self.remove_pull_rope_for_arrow(arrow);

        let anchor = if let Some(t) = struck.filter(|_| is_drawbridge || is_dynamic_prop) {
            let local = self.prop_pose(t).inverse().apply(at);
            RopeAnchor::Prop { prop: t, local }
        } else {
            RopeAnchor::World(at)
        };
        let target_pos = self.rope_anchor_pos(anchor);
        let head = self.head.position;
        let tail_pos = if let Some(origin) = loose_origin.filter(|&o| (o - head).length() <= 1.2) {
            Vec3::new(
                origin.x,
                origin.y.clamp((head.y - 0.7).max(0.5), head.y - 0.05),
                origin.z,
            )
        } else {
            self.default_tail_pos(target_pos)
        };
        let rope_len = (target_pos - tail_pos).length().max(0.8);

        let joint = if let RopeAnchor::Prop { prop, local } = anchor
            && is_dynamic_prop
        {
            let rj = RopeJointBuilder::new(rope_len)
                .local_anchor1(rv(tail_pos))
                .local_anchor2(rv(local))
                .contacts_enabled(true);
            Some(
                self.world
                    .insert_impulse_joint(self.ground, self.props[prop].body, rj),
            )
        } else {
            None
        };

        let station = struck
            .map(|t| self.props[t].spawn.station)
            .unwrap_or_else(|| self.props[arrow].spawn.station);

        self.rope.pull_ropes.push(PullRope {
            arrow,
            anchor,
            tail_pos,
            home_tail: tail_pos,
            rope_len,
            grabber: None,
            joint,
            station,
        });
        self.events.push(Event::RopeAttach {
            arrow,
            target: struck,
        });
    }

    pub(super) fn step_rope(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }

        // Raised Drawbridge fixtures created with `j.latch == true` and `j.start == 1.32`
        // should stay raised (unlatched) until pulled down flat to `0.0`.
        for i in 0..self.props.len() {
            if !self.is(i, Model::Drawbridge) {
                continue;
            }
            if let Some(f) = &mut self.props[i].fixture
                && f.latched
                && f.x > 0.1
            {
                f.latched = false;
            }
        }

        // Prune flying ropes whose arrow is no longer in flight.
        self.rope.flying.retain(|f| {
            f.arrow < self.props.len()
                && matches!(
                    self.props[f.arrow].arrow,
                    Some(archery::Arrow::Flying { .. })
                )
        });

        // Hand-over-hand pulling on active PullRopes.
        let rope_count = self.rope.pull_ropes.len();
        // First release any grabber whose hand opened, lost tracking, or picked up a prop.
        for rope_idx in 0..rope_count {
            let mut r = self.rope.pull_ropes[rope_idx];
            let anchor_pos = self.rope_anchor_pos(r.anchor);
            if let Some(g) = r.grabber {
                let hand = &self.hands[g.hand];
                let still_valid = hand.closed
                    && hand.target.is_some()
                    && self.holding(g.hand).is_none()
                    && !self.drawing(g.hand);
                if !still_valid {
                    r.grabber = None;
                    if (r.home_tail - self.head.position).length() > 1.0 {
                        r.home_tail = self.default_tail_pos(anchor_pos);
                    }
                    r.tail_pos = r.home_tail;
                    if let Some(jh) = r.joint
                        && let Some(j) = self.world.impulse_joints.get_mut(jh, true)
                    {
                        j.data.set_local_anchor1(rv(r.home_tail));
                    }
                }
            }
            self.rope.pull_ropes[rope_idx] = r;
        }

        // Allow each free closed hand to latch onto at most one PullRope (choosing
        // the closest tail, preferring newest on ties, or handing off seamlessly).
        for h in 0..2 {
            let hand = &self.hands[h];
            if !hand.closed || hand.target.is_none() || self.holding(h).is_some() || self.drawing(h)
            {
                continue;
            }
            let already_holding_rope = self
                .rope
                .pull_ropes
                .iter()
                .any(|r| r.grabber.is_some_and(|g| g.hand == h));
            if already_holding_rope {
                continue;
            }
            let palm = self.palm(h);
            let mut best: Option<(usize, f32)> = None;
            for (rope_idx, r) in self.rope.pull_ropes.iter().enumerate() {
                let d = if r.grabber.is_none() {
                    (palm - r.tail_pos).length()
                } else if hand.pressed {
                    (palm - r.tail_pos)
                        .length()
                        .min((palm - r.home_tail).length())
                } else {
                    continue;
                };
                if d <= ROPE_GRAB_RADIUS && best.is_none_or(|(_, best_d)| d <= best_d + 0.02) {
                    best = Some((rope_idx, d));
                }
            }
            if let Some((rope_idx, _)) = best {
                self.rope.pull_ropes[rope_idx].grabber = Some(RopeGrab {
                    hand: h,
                    last_palm: palm,
                    stroke_accum: 0.0,
                });
                self.hands[h].lock = None;
                self.hands[h].aim = None;
                self.hands[h].buzz = self.hands[h].buzz.max(0.3);
            }
        }

        // Apply pull strokes for every grabbed PullRope.
        for rope_idx in 0..rope_count {
            let mut r = self.rope.pull_ropes[rope_idx];
            let anchor_pos = self.rope_anchor_pos(r.anchor);

            // Apply pull stroke when grabbed.
            if let Some(mut g) = r.grabber {
                let palm = self.palm(g.hand);
                r.tail_pos = palm;
                let pull_dir = (palm - anchor_pos).normalize_or_zero();
                let delta = (palm - g.last_palm).dot(pull_dir).max(0.0);
                g.last_palm = palm;

                if delta > 0.0 {
                    g.stroke_accum += delta;
                    r.rope_len = (r.rope_len - delta).max(ROPE_MIN_LEN);

                    match r.anchor {
                        RopeAnchor::Prop { prop, .. } if self.is(prop, Model::Drawbridge) => {
                            let mut drawbridge_down = false;
                            if let Some(f) = &mut self.props[prop].fixture
                                && (!f.latched || f.x > DRAWBRIDGE_LATCH_EPS)
                            {
                                f.latched = false;
                                f.x = (f.x - delta * DRAWBRIDGE_RAD_PER_M).max(0.0);
                                let new_pose = if f.x <= DRAWBRIDGE_LATCH_EPS {
                                    f.x = 0.0;
                                    f.latched = true;
                                    drawbridge_down = true;
                                    f.pose_at(0.0)
                                } else {
                                    f.pose_at(f.x)
                                };
                                let b = &mut self.world.bodies[self.props[prop].body];
                                b.set_position(to_r(new_pose), true);
                                b.set_linvel(Vector::ZERO, true);
                                b.set_angvel(Vector::ZERO, true);
                            }
                            if drawbridge_down {
                                self.hands[g.hand].buzz = 1.0;
                                self.events.push(Event::DrawbridgeDown { prop });
                            }
                        }
                        RopeAnchor::Prop { prop, .. }
                            if self.props[prop].fixture.is_none()
                                && self.props[prop].held_by.is_none() =>
                        {
                            if let Some(jh) = r.joint
                                && let Some(j) = self.world.impulse_joints.get_mut(jh, true)
                            {
                                j.data.set_local_anchor1(rv(r.home_tail));
                                j.data.set_limits(JointAxis::LinX, [0.0, r.rope_len]);
                            }
                            let toward = (r.home_tail - anchor_pos).normalize_or_zero();
                            let b = &mut self.world.bodies[self.props[prop].body];
                            let mass = b.mass().max(0.1);
                            b.wake_up(true);
                            let impulse = toward * mass * (delta * 3.0).min(1.5);
                            b.apply_impulse(rv(impulse), true);
                        }
                        _ => {}
                    }

                    while g.stroke_accum >= ROPE_PULL_STROKE {
                        g.stroke_accum -= ROPE_PULL_STROKE;
                        self.hands[g.hand].buzz = self.hands[g.hand].buzz.max(0.45);
                        self.events.push(Event::RopePull {
                            rope: rope_idx,
                            length: r.rope_len,
                        });
                    }
                }
                r.grabber = Some(g);
            }

            self.rope.pull_ropes[rope_idx] = r;
        }

        // Zipline two-hand traversal check (launch end proximity prevents summit boomerang).
        let both_closed = self.hands[LEFT].closed
            && self.hands[RIGHT].closed
            && self.hands[LEFT].target.is_some()
            && self.hands[RIGHT].target.is_some();
        let palm_l = self.palm(LEFT);
        let palm_r = self.palm(RIGHT);
        let head_pos = self.head.position;
        let mut started = Vec::new();
        for z in &mut self.rope.ziplines {
            if z.cooldown > 0.0 {
                z.cooldown = (z.cooldown - dt).max(0.0);
            }
            if !z.rigged || z.cooldown > 0.0 || !both_closed {
                continue;
            }
            if (head_pos - z.start_post).length() <= 2.4
                && Self::palm_on_zipline_start(palm_l, z.start_post, z.end_post)
                && Self::palm_on_zipline_start(palm_r, z.start_post, z.end_post)
            {
                z.cooldown = ZIPLINE_COOLDOWN;
                started.push((z.start_post, z.end_post));
            }
        }
        for (from, to) in started {
            self.hands[LEFT].buzz = self.hands[LEFT].buzz.max(0.8);
            self.hands[RIGHT].buzz = self.hands[RIGHT].buzz.max(0.8);
            self.events.push(Event::ZiplineStart { from, to });
        }
    }

    pub(super) fn reset_rope(&mut self, station: usize) {
        self.rope
            .flying
            .retain(|f| f.arrow < self.props.len() && self.props[f.arrow].spawn.station != station);
        let mut idx = 0;
        while idx < self.rope.pull_ropes.len() {
            if self.rope.pull_ropes[idx].station == station {
                let removed = self.rope.pull_ropes.remove(idx);
                if let Some(jh) = removed.joint {
                    self.world.remove_impulse_joint(jh);
                }
            } else {
                idx += 1;
            }
        }
        for z in &mut self.rope.ziplines {
            let area = crate::area::area_of(z.start_post);
            let matches_station = match area {
                crate::area::AreaId::BeaconRidge => station == crate::area::BOW_STATION,
                crate::area::AreaId::Hub => station == room::ARCHERY,
                crate::area::AreaId::RelayDepot => station == crate::area::GUN_STATION,
            };
            if matches_station {
                z.rigged = false;
                z.cooldown = 0.0;
            }
        }
    }

    pub fn rope_views(&self) -> Vec<RopeView> {
        let mut views = Vec::new();
        for f in &self.rope.flying {
            if f.arrow >= self.props.len() || f.bow >= self.props.len() {
                continue;
            }
            let a = self.prop_pose(f.bow).position;
            let b = self.prop_pose(f.arrow).apply(Vec3::Z * model::ARROW_HALF);
            let len = (b - a).length();
            let sag = (0.04 * len).min(0.6);
            views.push(RopeView {
                points: rope_curve(a, b, sag),
                taut: false,
                tail: None,
                is_zipline: false,
            });
        }
        for r in &self.rope.pull_ropes {
            let a = self.rope_anchor_pos(r.anchor);
            let b = r.tail_pos;
            let dist = (b - a).length();
            let slack = (r.rope_len - dist).max(0.0);
            let taut = r.grabber.is_some() || slack < 0.08;
            let sag = if taut {
                (0.015 * dist).min(0.15)
            } else {
                (0.04 * dist + 0.35 * slack).min(1.5)
            };
            views.push(RopeView {
                points: rope_curve(a, b, sag),
                taut,
                tail: Some(b),
                is_zipline: false,
            });
        }
        for z in &self.rope.ziplines {
            if !z.rigged {
                continue;
            }
            let len = (z.end_post - z.start_post).length();
            let sag = (0.025 * len).min(0.45);
            views.push(RopeView {
                points: rope_curve(z.start_post, z.end_post, sag),
                taut: true,
                tail: None,
                is_zipline: true,
            });
        }
        views
    }
}
