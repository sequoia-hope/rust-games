//! Padlocks on hasps and breakable props that shatter into capped debris.
//!
//! Ephemeral debris chunks use a fixed-capacity pool of at most [`MAX_DEBRIS`]
//! entries inside `Sim::props`. Props are never removed from `Sim::props` so
//! existing prop indices remain stable across the entire simulation.

use super::*;

/// Maximum live ephemeral debris props at one time.
pub const MAX_DEBRIS: usize = 40;

/// Lifetime of each spawned debris fragment, seconds.
const DEBRIS_TTL: f32 = 5.0;

/// Minimum impact speed (m/s) from a contacting dynamic body to snap a padlock.
const PADLOCK_IMPACT_SPEED: f32 = 4.0;

#[derive(Clone, Copy, Debug)]
struct PadlockEntry {
    padlock_prop: usize,
    door_prop: usize,
    broken: bool,
}

#[derive(Clone, Copy, Debug)]
struct BreakableEntry {
    prop: usize,
    hp: u32,
    max_hp: u32,
    broken: bool,
}

#[derive(Clone, Copy, Debug)]
struct DebrisSlot {
    prop_idx: usize,
    ttl: f32,
}

#[derive(Clone, Debug)]
pub(super) struct DestructState {
    padlocks: Vec<PadlockEntry>,
    breakables: Vec<BreakableEntry>,
    debris: Vec<DebrisSlot>,
    seed: u32,
}

impl Default for DestructState {
    fn default() -> Self {
        Self {
            padlocks: Vec::new(),
            breakables: Vec::new(),
            debris: Vec::new(),
            seed: 0x5EED_C0DE,
        }
    }
}

impl DestructState {
    /// Deterministic pseudo-random float in `0.0..1.0`.
    fn next_unit(&mut self) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Deterministic pseudo-random float in `-1.0..1.0`.
    fn next_signed(&mut self) -> f32 {
        2.0 * self.next_unit() - 1.0
    }
}

impl Sim {
    /// Inserts a new prop into the simulation (preserving all existing prop
    /// indices) and returns its prop index.
    pub fn add_destruct_prop(&mut self, spawn: PropSpawn) -> usize {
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
            let impulse_joint = GenericJointBuilder::new(mask)
                .local_frame1(to_r(zero.then(frame)))
                .local_frame2(to_r(frame))
                .contacts_enabled(false);
            self.world
                .insert_impulse_joint(self.ground, body, impulse_joint);
            let f = Fixture {
                joint: j,
                anchor: zero.apply(j.anchor),
                axis: zero.rotation * j.axis,
                zero,
                x: j.start,
                latched: j.latch && j.start.abs() < 0.03,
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
            tucked: None,
            seated: None,
            gun: (spawn.kind == PropKind::Model(Model::Pistol)).then(armory::Gun::default),
            arrow: None,
            shot_at: 0,
            locked: false,
            last_world_pos: None,
            uncallable: false,
            untakeable: false,
            rope_target: false,
            assist: 0.0,
            float_home: None,
            float_v: Vec3::ZERO,
            float_t: 0.0,
        });
        if spawn.stashed {
            self.hide(idx);
        }
        self.prev = self.poses();
        idx
    }

    /// Registers `padlock_prop` as locking `door_prop`. While unbroken, the
    /// door is locked (`locked == true`) and the padlock stays kinematic on its
    /// hasp.
    pub fn register_padlock(&mut self, padlock_prop: usize, door_prop: usize) {
        self.props[door_prop].locked = true;
        let body = self.props[padlock_prop].body;
        let b = &mut self.world.bodies[body];
        b.set_body_type(RigidBodyType::KinematicPositionBased, true);
        b.set_linvel(Vector::ZERO, true);
        b.set_angvel(Vector::ZERO, true);
        if let Some(entry) = self
            .destruct
            .padlocks
            .iter_mut()
            .find(|p| p.padlock_prop == padlock_prop)
        {
            entry.door_prop = door_prop;
            entry.broken = false;
        } else {
            self.destruct.padlocks.push(PadlockEntry {
                padlock_prop,
                door_prop,
                broken: false,
            });
        }
    }

    /// Registers `prop` as a breakable object with `hp` hit points.
    pub fn register_breakable(&mut self, prop: usize, hp: u32) {
        let hp = hp.max(1);
        if let Some(entry) = self.destruct.breakables.iter_mut().find(|b| b.prop == prop) {
            entry.hp = hp;
            entry.max_hp = hp;
            entry.broken = false;
        } else {
            self.destruct.breakables.push(BreakableEntry {
                prop,
                hp,
                max_hp: hp,
                broken: false,
            });
        }
    }

    /// Spawns `count` dynamic `Model::Debris` chunks bursting outward from `at`
    /// using the fixed-capacity pool (capped at [`MAX_DEBRIS`]).
    pub fn spawn_debris_burst(&mut self, at: Vec3, color: [u8; 3], count: usize, station: usize) {
        let n = count.max(1) as f32;
        for k in 0..count {
            let angle = (k as f32 / n) * std::f32::consts::TAU + 0.35 * self.destruct.next_signed();
            let radial = 0.06 + 0.08 * self.destruct.next_unit();
            let up = 0.03 + 0.09 * self.destruct.next_unit();
            let dir = Vec3::new(angle.cos(), 0.0, angle.sin());
            let pos = at + dir * radial + Vec3::Y * up;
            let horiz_speed = 1.1 + 1.6 * self.destruct.next_unit();
            let up_speed = 1.2 + 1.4 * self.destruct.next_unit();
            let vel = dir * horiz_speed + Vec3::Y * up_speed;
            let angvel = Vec3::new(
                6.0 * self.destruct.next_signed(),
                6.0 * self.destruct.next_signed(),
                6.0 * self.destruct.next_signed(),
            );
            let rot = Quat::from_euler(
                glam::EulerRot::YXZ,
                std::f32::consts::PI * self.destruct.next_signed(),
                std::f32::consts::PI * self.destruct.next_signed(),
                std::f32::consts::PI * self.destruct.next_signed(),
            );
            self.spawn_one_debris(Pose::new(pos, rot), vel, angvel, color, station);
        }
    }

    fn spawn_one_debris(
        &mut self,
        pose: Pose,
        vel: Vec3,
        angvel: Vec3,
        color: [u8; 3],
        station: usize,
    ) {
        // 1. Reuse any inactive pooled slot (`ttl <= 0.0`).
        let reuse = self.destruct.debris.iter().position(|d| d.ttl <= 0.0);
        if let Some(slot_idx) = reuse {
            let prop_idx = self.destruct.debris[slot_idx].prop_idx;
            self.recycle_debris_slot(slot_idx, prop_idx, pose, vel, angvel, color, station);
            return;
        }

        // 2. Otherwise allocate a new debris prop if under `MAX_DEBRIS`.
        if self.destruct.debris.len() < MAX_DEBRIS {
            let body = self.world.insert_body(
                RigidBodyBuilder::dynamic()
                    .pose(to_r(pose))
                    .linvel(rv(vel))
                    .angvel(rv(angvel))
                    .ccd_enabled(true)
                    .angular_damping(0.2)
                    .gravity_scale(1.0)
                    .can_sleep(true),
            );
            let collider = self.world.insert_collider(
                prop_collider(PropKind::Model(Model::Debris), false)
                    .collision_groups(prop_groups(true)),
                Some(body),
            );
            let prop_idx = self.props.len();
            self.props.push(Prop {
                spawn: PropSpawn {
                    kind: PropKind::Model(Model::Debris),
                    at: pose.position,
                    yaw: 0.0,
                    turn: pose.rotation,
                    stashed: false,
                    station,
                    color,
                },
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
                fixture: None,
                rounds: 0,
                stashed: false,
                pocket: None,
                tucked: None,
                seated: None,
                gun: None,
                arrow: None,
                shot_at: 0,
                locked: false,
                last_world_pos: None,
                uncallable: false,
                untakeable: false,
                rope_target: false,
                assist: 0.0,
                float_home: None,
                float_v: Vec3::ZERO,
                float_t: 0.0,
            });
            self.destruct.debris.push(DebrisSlot {
                prop_idx,
                ttl: DEBRIS_TTL,
            });
            return;
        }

        // 3. Pool is full: evict the oldest live debris slot (smallest remaining `ttl`).
        if let Some((slot_idx, _)) = self
            .destruct
            .debris
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| a.ttl.total_cmp(&b.ttl))
        {
            let prop_idx = self.destruct.debris[slot_idx].prop_idx;
            self.recycle_debris_slot(slot_idx, prop_idx, pose, vel, angvel, color, station);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn recycle_debris_slot(
        &mut self,
        slot_idx: usize,
        prop_idx: usize,
        pose: Pose,
        vel: Vec3,
        angvel: Vec3,
        color: [u8; 3],
        station: usize,
    ) {
        self.detach_prop_from_hands(prop_idx);
        let p = &mut self.props[prop_idx];
        p.spawn.color = color;
        p.spawn.station = station;
        p.spawn.at = pose.position;
        p.spawn.turn = pose.rotation;
        p.stashed = false;
        p.last_world_pos = None;
        p.flight = None;
        p.pocket = None;
        p.seated = None;
        p.hands_off_until = 0;
        let (body, collider) = (p.body, p.collider);
        let b = &mut self.world.bodies[body];
        b.set_body_type(RigidBodyType::Dynamic, true);
        b.set_position(to_r(pose), true);
        b.set_linvel(rv(vel), true);
        b.set_angvel(rv(angvel), true);
        self.world.colliders[collider].set_collision_groups(prop_groups(true));
        self.destruct.debris[slot_idx].ttl = DEBRIS_TTL;
    }

    pub(super) fn detach_prop_from_hands(&mut self, prop_idx: usize) {
        if let Some(h) = self.props[prop_idx].held_by {
            self.release(h, false);
        }
        for hand in &mut self.hands {
            for slot in [&mut hand.aim, &mut hand.lock, &mut hand.hover] {
                if *slot == Some(prop_idx) {
                    *slot = None;
                }
            }
        }
    }

    fn break_padlock(&mut self, entry_idx: usize, impulse_vel: Vec3) {
        let entry = &mut self.destruct.padlocks[entry_idx];
        if entry.broken {
            return;
        }
        entry.broken = true;
        let padlock = entry.padlock_prop;
        let door = entry.door_prop;
        self.props[door].locked = false;
        let body = self.props[padlock].body;
        let b = &mut self.world.bodies[body];
        b.set_body_type(RigidBodyType::Dynamic, true);
        b.set_linvel(rv(impulse_vel), true);
        b.set_angvel(rv(Vec3::new(4.0, 2.5, -3.0)), true);
        self.world.colliders[self.props[padlock].collider].set_collision_groups(prop_groups(true));
        self.events.push(Event::PadlockBreak { padlock, door });
    }

    fn damage_prop(&mut self, prop: usize, hit_dir: Vec3) {
        // 1. Check padlocks first.
        if let Some(idx) = self
            .destruct
            .padlocks
            .iter()
            .position(|p| !p.broken && p.padlock_prop == prop)
        {
            let outward = -hit_dir.normalize_or_zero();
            let vel = outward * 0.8 + Vec3::new(0.2, -1.4, 0.0);
            self.break_padlock(idx, vel);
            return;
        }

        // 2. Check registered breakables (or auto-register built-in breakable kinds).
        let entry_idx =
            if let Some(idx) = self.destruct.breakables.iter().position(|b| b.prop == prop) {
                if self.destruct.breakables[idx].broken {
                    return;
                }
                Some(idx)
            } else if let Some(default_hp) = default_breakable_hp(self.props[prop].spawn.kind) {
                let idx = self.destruct.breakables.len();
                self.destruct.breakables.push(BreakableEntry {
                    prop,
                    hp: default_hp,
                    max_hp: default_hp,
                    broken: false,
                });
                Some(idx)
            } else {
                None
            };

        let Some(idx) = entry_idx else {
            return;
        };

        let entry = &mut self.destruct.breakables[idx];
        entry.hp = entry.hp.saturating_sub(1);
        if entry.hp > 0 {
            return;
        }
        entry.broken = true;
        self.shatter_prop(prop);
    }

    fn shatter_prop(&mut self, prop: usize) {
        self.detach_prop_from_hands(prop);
        let at = self.prop_pose(prop).position;
        let color = self.props[prop].spawn.color;
        let station = self.props[prop].spawn.station;
        let count = debris_count_for(self.props[prop].spawn.kind);
        self.hide(prop);
        self.events.push(Event::Shatter { prop });
        self.spawn_debris_burst(at, color, count, station);
    }

    pub(super) fn step_destruct(&mut self, dt: f32) {
        // Tick down active debris lifetimes and hide expired fragments for reuse.
        let mut expired = Vec::new();
        for slot in &mut self.destruct.debris {
            if slot.ttl > 0.0 {
                slot.ttl -= dt;
                if slot.ttl <= 0.0 {
                    slot.ttl = 0.0;
                    expired.push(slot.prop_idx);
                }
            }
        }
        for prop_idx in expired {
            self.detach_prop_from_hands(prop_idx);
            self.hide(prop_idx);
        }

        // Check fast physical impacts on unbroken padlocks.
        let mut fast_hits = Vec::new();
        for (idx, entry) in self.destruct.padlocks.iter().enumerate() {
            if entry.broken {
                continue;
            }
            let c = self.props[entry.padlock_prop].collider;
            for pair in self.world.narrow_phase.contact_pairs_with(c) {
                if !pair.has_any_active_contact() {
                    continue;
                }
                let other = if pair.collider1 == c {
                    pair.collider2
                } else {
                    pair.collider1
                };
                if let Some(parent) = self.world.colliders[other].parent() {
                    let v = gv(self.world.bodies[parent].linvel());
                    if v.length() >= PADLOCK_IMPACT_SPEED {
                        fast_hits.push((idx, v.normalize_or_zero()));
                        break;
                    }
                }
            }
        }
        for (idx, dir) in fast_hits {
            let vel = dir * 1.0 + Vec3::new(0.0, -1.2, 0.0);
            self.break_padlock(idx, vel);
        }
    }

    pub(super) fn on_shot_destruct(
        &mut self,
        _from: Vec3,
        dir: Vec3,
        struck: Option<usize>,
        _at: Vec3,
    ) {
        let Some(prop) = struck else {
            return;
        };
        self.damage_prop(prop, dir);
    }

    pub(super) fn on_arrow_hit_destruct(&mut self, struck: Option<usize>, _at: Vec3, v: Vec3) {
        let Some(prop) = struck else {
            return;
        };
        self.damage_prop(prop, v);
    }

    pub(super) fn reset_destruct(&mut self, station: usize) {
        // Restore padlocks belonging to `station` back to locked/kinematic state.
        let padlocks_to_restore: Vec<(usize, usize)> = self
            .destruct
            .padlocks
            .iter_mut()
            .filter_map(|entry| {
                let matches = self.props[entry.padlock_prop].spawn.station == station
                    || self.props[entry.door_prop].spawn.station == station;
                if matches {
                    entry.broken = false;
                    Some((entry.padlock_prop, entry.door_prop))
                } else {
                    None
                }
            })
            .collect();
        for (padlock_prop, door_prop) in padlocks_to_restore {
            self.props[door_prop].locked = true;
            let spawn_pose = self.props[padlock_prop].spawn.pose();
            let body = self.props[padlock_prop].body;
            let b = &mut self.world.bodies[body];
            b.set_body_type(RigidBodyType::KinematicPositionBased, true);
            b.set_position(to_r(spawn_pose), true);
            b.set_linvel(Vector::ZERO, true);
            b.set_angvel(Vector::ZERO, true);
            self.world.colliders[self.props[padlock_prop].collider]
                .set_collision_groups(prop_groups(true));
        }

        // Restore breakables belonging to `station`.
        for entry in &mut self.destruct.breakables {
            if self.props[entry.prop].spawn.station == station {
                entry.hp = entry.max_hp;
                entry.broken = false;
            }
        }

        // Hide all pooled debris belonging to `station` (note `reset_station`
        // un-stashed props matching `station` right before calling us).
        let debris_to_hide: Vec<usize> = self
            .destruct
            .debris
            .iter_mut()
            .filter_map(|slot| {
                if self.props[slot.prop_idx].spawn.station == station {
                    slot.ttl = 0.0;
                    Some(slot.prop_idx)
                } else {
                    None
                }
            })
            .collect();
        for prop_idx in debris_to_hide {
            self.hide(prop_idx);
        }
    }

    pub fn live_debris_count(&self) -> usize {
        self.destruct.debris.iter().filter(|d| d.ttl > 0.0).count()
    }

    pub(super) fn is_debris(&self, i: usize) -> bool {
        self.destruct.debris.iter().any(|d| d.prop_idx == i)
    }
}

fn default_breakable_hp(kind: PropKind) -> Option<u32> {
    match kind {
        PropKind::Bottle | PropKind::Can | PropKind::Model(Model::GlassPane) => Some(1),
        PropKind::Model(Model::Crate) => Some(2),
        PropKind::Model(Model::Barricade) => Some(3),
        _ => None,
    }
}

fn debris_count_for(kind: PropKind) -> usize {
    match kind {
        PropKind::Bottle | PropKind::Can => 4,
        _ => 5,
    }
}
