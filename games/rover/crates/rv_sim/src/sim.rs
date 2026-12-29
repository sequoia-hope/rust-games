//! The physics: Rover as a Rapier multibody on the test pad, stepped at a
//! fixed rate.
//!
//! Rover is a tree of bodies in reduced coordinates. The chassis is the free
//! root; each corner hangs from it by three joints:
//!
//! ```text
//! chassis ─prismatic Y─▶ strut ─revolute Y─▶ knuckle ═revolute X═▶ wheel
//!          suspension              steering                drive
//! ```
//!
//! Each joint's implicit, force-based motor is the part it models: a spring
//! and damper with preload on the strut, a position servo on the knuckle
//! (locked by its limits in skid mode), and a speed controller with a torque
//! limit on the axle. Implicit motors stay stable at stiffnesses where
//! explicit forces would not, and a multibody's joints do not drift apart the
//! way impulse joints do under a heavy chassis.
//!
//! The wheels alone are not in the multibody: each is a plain rigid body on
//! an impulse joint (the `═` above). Rapier solves a rigid body's contact
//! friction as one coupled 2×2 problem, but a multibody link's as two
//! separate world-axis directions, and on a wheel (light to spin, heavy to
//! push sideways) that made the grip depend on which way the rover faced:
//! a skid-steer turn ran 8× faster heading 45° than heading north
//! (docs/DECISIONS.md, R2).

use rapier3d::prelude::*;

use crate::config::{Config, SteerMode};
use crate::drive::{self, Action, WheelTargets, is_front, is_left};
use crate::level::Level;
use crate::obs::Observation;
use crate::pad::{self, ROVER, Surface, WORLD};
use crate::workshop;

/// One corner's bodies, colliders and degrees of freedom.
#[derive(Clone, Copy, Debug)]
struct Corner {
    strut: RigidBodyHandle,
    knuckle: RigidBodyHandle,
    wheel: RigidBodyHandle,
    wheel_collider: ColliderHandle,
    /// The axle: knuckle to wheel.
    axle: ImpulseJointHandle,
    /// The multibody link ids of the strut's and knuckle's joints.
    strut_link: usize,
    knuckle_link: usize,
    /// Their generalized-coordinate indices.
    strut_dof: usize,
    knuckle_dof: usize,
}

/// A fixed piece of the world, for the renderer.
#[derive(Clone, Debug)]
pub struct StaticMesh {
    pub surface: Surface,
    /// World-space triangle vertices and their indices.
    pub positions: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
}

/// A rigid transform: position and rotation (x, y, z, w).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct BodyPose {
    pub position: [f32; 3],
    pub rotation: [f32; 4],
}

impl BodyPose {
    fn of(p: &Pose) -> Self {
        let t = p.translation;
        let r = p.rotation;
        Self {
            position: [t.x, t.y, t.z],
            rotation: [r.x, r.y, r.z, r.w],
        }
    }
}

/// Where Rover's parts are, for a renderer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RoverPose {
    pub chassis: BodyPose,
    /// The steering knuckles (they carry the suspension's travel and the
    /// steering angle, not the wheel's spin).
    pub knuckles: [BodyPose; 4],
    pub wheels: [BodyPose; 4],
}

/// The workshop's roll-up door: a curtain that slides up out of its opening
/// at a fixed speed, part of the simulation like everything the wheels meet.
#[derive(Clone, Copy, Debug)]
struct Door {
    body: RigidBodyHandle,
    /// How far up it is, m, and whether it is going up (or staying there).
    lift: f32,
    open: bool,
}

/// The door's speed, m/s.
const DOOR_SPEED: f32 = 0.55;

/// Rover in one of the levels.
pub struct Sim {
    pub world: PhysicsWorld,
    cfg: Config,
    level: Level,
    door: Option<Door>,
    mode: SteerMode,
    chassis: RigidBodyHandle,
    chassis_collider: ColliderHandle,
    multibody: MultibodyIndex,
    corners: [Corner; 4],
    /// The fixed pieces and what they are made of.
    statics: Vec<(ColliderHandle, Surface)>,
    /// The speed targets the motor controller is ramping toward, and where
    /// it has got to, m/s at the tire.
    ramped: [f32; 4],
    /// How far each wheel's side has crept since it was stopped to be held,
    /// rad.
    crept: [f32; 4],
    targets: WheelTargets,
    steps: u64,
}

impl Sim {
    /// Rover at the start of the test pad, with `cfg`'s numbers.
    pub fn new(cfg: Config) -> Self {
        Self::in_level(cfg, Level::Pad)
    }

    /// Rover at the start of `level`; the workshop's door is shut.
    pub fn in_level(cfg: Config, level: Level) -> Self {
        let mut world = PhysicsWorld::new();
        world.gravity = Vector::new(0.0, -9.81, 0.0);
        world.integration_parameters.dt = cfg.dt();
        world.integration_parameters.num_solver_iterations = cfg.sim.solver_iterations;
        // The stabilization pass corrects penetration without friction: a
        // parked rover would creep down a slope on it (Mech Works measured
        // the same on its feet).
        world
            .integration_parameters
            .num_internal_stabilization_iterations = 0;

        let ground = world.insert_body(RigidBodyBuilder::fixed());
        let mut statics = Vec::new();
        let pieces = match level {
            Level::Pad => pad::pieces(),
            Level::Workshop => workshop::pieces(),
        };
        for p in pieces {
            let h = world.insert_collider(
                p.collider
                    .friction(p.surface.grip())
                    .friction_combine_rule(CoefficientCombineRule::Multiply)
                    .collision_groups(pad::world_groups()),
                Some(ground),
            );
            statics.push((h, p.surface));
        }

        let door = (level == Level::Workshop).then(|| Door {
            body: insert_door(&mut world),
            lift: 0.0,
            open: false,
        });

        let mode = cfg.steering.mode;
        let (chassis, chassis_collider, multibody, corners) = build_rover(&mut world, &cfg);
        let mut sim = Self {
            world,
            cfg,
            level,
            door,
            mode,
            chassis,
            chassis_collider,
            multibody,
            corners,
            statics,
            ramped: [0.0; 4],
            crept: [0.0; 4],
            targets: WheelTargets::default(),
            steps: 0,
        };
        sim.apply_mode();
        let [x, z] = level.start();
        sim.place(x, z, 0.0);
        sim
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }

    pub fn level(&self) -> Level {
        self.level
    }

    /// How far the workshop's door is open, 0 to 1 (0 where there is none).
    pub fn door(&self) -> f32 {
        self.door.map_or(0.0, |d| d.lift / workshop::DOOR_HEIGHT)
    }

    /// Whether the door is open or opening.
    pub fn door_opening(&self) -> bool {
        self.door.is_some_and(|d| d.open)
    }

    /// Sends the door up or down. It goes back up by itself rather than
    /// close on Rover.
    pub fn set_door(&mut self, open: bool) {
        if let Some(d) = &mut self.door {
            d.open = open;
        }
    }

    /// Puts the door where it was going at once (a reload, a picture).
    pub fn put_door(&mut self, open: bool) {
        let Some(d) = &mut self.door else { return };
        d.open = open;
        d.lift = if open { workshop::DOOR_HEIGHT } else { 0.0 };
        let pose = workshop::door_pose(d.lift);
        self.world.bodies[d.body].set_position(pose, true);
        for &c in self.world.bodies[d.body].colliders() {
            self.world.colliders[c].set_position(pose);
        }
    }

    /// Moves the door through one step.
    fn step_door(&mut self) {
        let dt = self.cfg.dt();
        let Some(mut d) = self.door else { return };
        if !d.open && d.lift > 0.0 {
            // The eye across the doorway: Rover's any part of the way in.
            let p = self.world.bodies[self.chassis].translation();
            let reach = 0.5 * self.cfg.wheels.wheelbase + self.cfg.wheels.radius + 0.2;
            let across = 0.5 * workshop::DOOR_WIDTH + reach;
            if (p.z - workshop::DOOR_Z).abs() < reach && (p.x - workshop::DOOR_X).abs() < across {
                d.open = true;
            }
        }
        let go = if d.open { DOOR_SPEED } else { -DOOR_SPEED };
        d.lift = (d.lift + go * dt).clamp(0.0, workshop::DOOR_HEIGHT);
        self.world.bodies[d.body].set_next_kinematic_position(workshop::door_pose(d.lift));
        self.door = Some(d);
    }

    /// How far a ray from `from` toward `dir` (a unit vector) goes before it
    /// meets the world, m, up to `max`: a camera's way back to Rover.
    pub fn clear(&self, from: [f32; 3], dir: [f32; 3], max: f32) -> f32 {
        let ray = Ray::new(
            Vector::new(from[0], from[1], from[2]),
            Vector::new(dir[0], dir[1], dir[2]),
        );
        let filter = QueryFilter::exclude_dynamic();
        self.world
            .cast_ray(&ray, max, true, filter)
            .map_or(max, |(_, t)| t)
    }

    pub fn mode(&self) -> SteerMode {
        self.mode
    }

    /// Changes how throttle and steer are mixed, live.
    pub fn set_mode(&mut self, mode: SteerMode) {
        self.mode = mode;
        self.apply_mode();
    }

    /// Seconds simulated since the start.
    pub fn time(&self) -> f32 {
        self.steps as f32 * self.cfg.dt()
    }

    pub fn steps(&self) -> u64 {
        self.steps
    }

    fn mb(&self) -> &Multibody {
        self.world
            .multibody_joints
            .get_multibody(self.multibody)
            .expect("the rover")
    }

    fn mb_mut(&mut self) -> &mut Multibody {
        self.world
            .multibody_joints
            .get_multibody_mut(self.multibody)
            .expect("the rover")
    }

    /// Locks the knuckles in skid mode, frees them to their lock otherwise.
    fn apply_mode(&mut self) {
        let lock = if self.mode.steers() {
            1.15 * self.cfg.steering.max_angle
        } else {
            0.0
        };
        let corners = self.corners;
        let mb = self.mb_mut();
        for c in corners {
            let data = &mut mb.link_mut(c.knuckle_link).unwrap().joint.data;
            data.set_limits(JointAxis::AngX, [-lock, lock]);
        }
    }

    /// Puts Rover at rest at (x, z) on the floor there, facing `yaw` from -Z
    /// (positive turns it right), its suspension at its static sag.
    pub fn place(&mut self, x: f32, z: f32, yaw: f32) {
        let cfg = self.cfg.clone();
        let sag = cfg.static_suspension();
        let corners = self.corners;
        let mb = self.mb_mut();
        // The joints to their rest positions.
        let mut disp = vec![0.0; mb.ndofs()];
        for c in &corners {
            let link = mb.link(c.strut_link).unwrap();
            disp[c.strut_dof] = sag - link.joint.coords()[0];
            disp[c.knuckle_dof] = -mb.link(c.knuckle_link).unwrap().joint.coords()[3];
        }
        mb.apply_displacements(&disp);
        mb.generalized_velocity_mut().fill(0.0);
        // The root, by its body.
        let height =
            self.level.floor(x, z) + (cfg.wheels.radius + cfg.wheels.mount_drop - sag + 0.002);
        let pose = Pose::from_parts(Vector::new(x, height, z), Rotation::from_rotation_y(-yaw));
        self.world.bodies[self.chassis].set_position(pose, true);
        self.world.bodies[self.chassis].set_linvel(Vector::ZERO, true);
        self.world.bodies[self.chassis].set_angvel(Vector::ZERO, true);
        let world = &mut self.world;
        let mb = world
            .multibody_joints
            .get_multibody_mut(self.multibody)
            .unwrap();
        // The links follow the root's body, and the colliders their bodies
        // (they would only on the next step otherwise).
        mb.forward_kinematics(&world.bodies, true);
        mb.update_rigid_bodies(&mut world.bodies, true);
        // The wheels sit on their knuckles, still.
        for c in &self.corners {
            let pose = *world.bodies[c.knuckle].position();
            let wheel = &mut world.bodies[c.wheel];
            wheel.set_position(pose, true);
            wheel.set_linvel(Vector::ZERO, true);
            wheel.set_angvel(Vector::ZERO, true);
        }
        let mut bodies = vec![self.chassis];
        for c in &self.corners {
            bodies.extend([c.strut, c.knuckle, c.wheel]);
        }
        for b in bodies {
            let pose = *world.bodies[b].position();
            for &c in world.bodies[b].colliders() {
                let local = *world.colliders[c].position_wrt_parent().unwrap();
                world.colliders[c].set_position(pose * local);
            }
        }
        self.ramped = [0.0; 4];
        self.crept = [0.0; 4];
        self.targets = WheelTargets::default();
    }

    /// Back to the start, as if new (the step count and the door too).
    pub fn reset(&mut self) {
        let cfg = self.cfg.clone();
        let mode = self.mode;
        *self = Sim::in_level(cfg, self.level);
        self.set_mode(mode);
    }

    /// One physics step under `action`.
    pub fn step(&mut self, action: Action) {
        let dt = self.cfg.dt();
        self.targets = drive::mix(&self.cfg, self.mode, action);
        // The motor controller's acceleration limit.
        let ramp = self.cfg.drive.max_speed / self.cfg.drive.ramp_time * dt;
        for w in 0..4 {
            let d = self.targets.speed[w] - self.ramped[w];
            self.ramped[w] += d.clamp(-ramp, ramp);
        }
        let r = self.cfg.wheels.radius;
        let gain = self.cfg.drive.speed_gain;
        let torque = self.cfg.drive.max_torque;
        // Stopped and told to stay, the controller holds each side where it
        // is, as a speed loop alone can't on a slope. By the side, not the
        // wheel: front and rear wheels turn against each other a little as
        // the suspension settles, and holding that would wind them up.
        let (hold, slow) = (self.cfg.drive.hold_gain, self.cfg.drive.hold_speed);
        let rates = self.corners.map(|c| self.wheel_rate(&c));
        for side in 0..2 {
            let (f, b) = (side, side + 2);
            let rate = 0.5 * (rates[f] + rates[b]);
            let stay = [f, b]
                .iter()
                .all(|&w| self.targets.speed[w] == 0.0 && self.ramped[w] == 0.0);
            let crept = if stay && hold > 0.0 && (rate * r).abs() < slow {
                (self.crept[f] + rate * dt).clamp(-torque / hold, torque / hold)
            } else {
                0.0
            };
            (self.crept[f], self.crept[b]) = (crept, crept);
        }
        let back = self.crept.map(|c| -c * hold / gain);
        let st = self.cfg.steering.clone();
        let (ramped, angles, corners) = (self.ramped, self.targets.angle, self.corners);
        for (w, c) in corners.iter().enumerate() {
            let axle = self.world.impulse_joints.get_mut(c.axle, true).unwrap();
            axle.data
                .set_motor_velocity(JointAxis::AngX, ramped[w] / r + back[w], gain);
            axle.data.set_motor_max_force(JointAxis::AngX, torque);
        }
        let mb = self.mb_mut();
        for (w, c) in corners.iter().enumerate() {
            let data = &mut mb.link_mut(c.knuckle_link).unwrap().joint.data;
            data.set_motor_position(
                JointAxis::AngX,
                angles[w],
                st.servo_stiffness,
                st.servo_damping,
            );
        }
        self.step_door();
        self.world.step();
        self.steps += 1;
    }

    /// `n` steps under the same action (a policy's action repeat).
    pub fn step_n(&mut self, action: Action, n: usize) -> Observation {
        for _ in 0..n {
            self.step(action);
        }
        self.observe()
    }

    /// What the rover's sensors would say now.
    pub fn observe(&self) -> Observation {
        let body = &self.world.bodies[self.chassis];
        let pose = *body.position();
        let mb = self.mb();
        let v = mb.generalized_velocity();
        // The free root's six coordinates: linear then angular, world frame.
        let lin = Vector::new(v[0], v[1], v[2]);
        let ang = Vector::new(v[3], v[4], v[5]);
        let local = pose.rotation.inverse() * lin;
        let r = self.cfg.wheels.radius;
        let mut o = Observation {
            time: self.time(),
            position: [pose.translation.x, pose.translation.y, pose.translation.z],
            rotation: [
                pose.rotation.x,
                pose.rotation.y,
                pose.rotation.z,
                pose.rotation.w,
            ],
            linear_velocity: [lin.x, lin.y, lin.z],
            angular_velocity: [ang.x, ang.y, ang.z],
            local_velocity: [local.x, local.y, local.z],
            ..Default::default()
        };
        for (w, c) in self.corners.iter().enumerate() {
            let rate = self.wheel_rate(c);
            o.wheel_rate[w] = rate;
            o.wheel_speed[w] = rate * r;
            o.wheel_target[w] = self.ramped[w];
            o.steer_angle[w] = mb.link(c.knuckle_link).unwrap().joint.coords()[3];
            o.suspension[w] =
                mb.link(c.strut_link).unwrap().joint.coords()[0] + self.cfg.suspension.travel;
            let (touch, force) = self.contact(c.wheel_collider);
            o.wheel_contact[w] = touch;
            o.wheel_load[w] = force;
        }
        o.belly_contact = self.contact(self.chassis_collider).0;
        o
    }

    /// A wheel's spin relative to its knuckle, rad/s, positive forward.
    fn wheel_rate(&self, c: &Corner) -> f32 {
        let b = &self.world.bodies;
        let knuckle = &b[c.knuckle];
        // The axle is the knuckle's -X.
        let axle = *knuckle.rotation() * -Vector::X;
        (b[c.wheel].angvel() - knuckle.angvel()).dot(axle)
    }

    /// Whether a collider touches anything, and the contact force, N.
    fn contact(&self, collider: ColliderHandle) -> (bool, f32) {
        let mut touching = false;
        let mut force = 0.0;
        for pair in self.world.narrow_phase.contact_pairs_with(collider) {
            if pair.has_any_active_contact() {
                touching = true;
                force += pair.total_impulse().length() / self.cfg.dt();
            }
        }
        (touching, force)
    }

    /// Where every part is, for drawing.
    pub fn pose(&self) -> RoverPose {
        let b = &self.world.bodies;
        RoverPose {
            chassis: BodyPose::of(b[self.chassis].position()),
            knuckles: self.corners.map(|c| BodyPose::of(b[c.knuckle].position())),
            wheels: self.corners.map(|c| BodyPose::of(b[c.wheel].position())),
        }
    }

    /// A fingerprint of the whole state: every body's pose and velocity,
    /// bit for bit. Two runs with the same actions have the same hash.
    pub fn state_hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |x: f32| {
            for b in x.to_bits().to_le_bytes() {
                h ^= b as u64;
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
        };
        let mut handles = vec![self.chassis];
        for c in &self.corners {
            handles.extend([c.strut, c.knuckle, c.wheel]);
        }
        for hd in handles {
            let p = self.world.bodies[hd].position();
            for x in [
                p.translation.x,
                p.translation.y,
                p.translation.z,
                p.rotation.x,
                p.rotation.y,
                p.rotation.z,
                p.rotation.w,
            ] {
                eat(x);
            }
        }
        for &x in self.mb().generalized_velocity().iter() {
            eat(x);
        }
        for c in &self.corners {
            let w = &self.world.bodies[c.wheel];
            for v in [w.linvel(), w.angvel()] {
                eat(v.x);
                eat(v.y);
                eat(v.z);
            }
        }
        if let Some(d) = &self.door {
            eat(d.lift);
            eat(if d.open { 1.0 } else { 0.0 });
        }
        h
    }

    /// The world's fixed pieces as triangles, for the renderer.
    pub fn static_meshes(&self) -> Vec<StaticMesh> {
        self.statics
            .iter()
            .map(|&(h, surface)| {
                let c = &self.world.colliders[h];
                let (verts, tris) = to_trimesh(c.shape());
                let pose = c.position();
                StaticMesh {
                    surface,
                    positions: verts
                        .iter()
                        .map(|v| {
                            let p = pose.transform_point(*v);
                            [p.x, p.y, p.z]
                        })
                        .collect(),
                    indices: tris.iter().flatten().copied().collect(),
                }
            })
            .collect()
    }

    /// The chassis's height above a flat ground, for checks.
    pub fn chassis_height(&self) -> f32 {
        self.world.bodies[self.chassis].translation().y
    }
}

/// The door's curtain: one flat plate the height of its opening.
fn insert_door(world: &mut PhysicsWorld) -> RigidBodyHandle {
    let body = world
        .insert_body(RigidBodyBuilder::kinematic_position_based().pose(workshop::door_pose(0.0)));
    world.insert_collider(
        ColliderBuilder::cuboid(
            0.5 * workshop::DOOR_WIDTH,
            0.5 * workshop::DOOR_HEIGHT,
            0.5 * workshop::DOOR_THICK,
        )
        .friction(Surface::Metal.grip())
        .friction_combine_rule(CoefficientCombineRule::Multiply)
        .collision_groups(pad::world_groups()),
        Some(body),
    );
    body
}

/// The triangles of a shape, in its own frame.
fn to_trimesh(shape: &dyn Shape) -> (Vec<Vector>, Vec<[u32; 3]>) {
    if let Some(s) = shape.as_cuboid() {
        s.to_trimesh()
    } else if let Some(s) = shape.as_convex_polyhedron() {
        s.to_trimesh()
    } else if let Some(s) = shape.as_heightfield() {
        s.to_trimesh()
    } else if let Some(s) = shape.as_ball() {
        s.to_trimesh(12, 24)
    } else {
        (Vec::new(), Vec::new())
    }
}

/// Builds Rover in `world` (at the origin; [`Sim::place`] moves it).
fn build_rover(
    world: &mut PhysicsWorld,
    cfg: &Config,
) -> (RigidBodyHandle, ColliderHandle, MultibodyIndex, [Corner; 4]) {
    let groups = InteractionGroups::new(ROVER, WORLD, InteractionTestMode::And);
    let [hx, hy, hz] = cfg.chassis.half_extents;
    let m = cfg.chassis.mass;
    let com = cfg.chassis.com_offset;
    let chassis = world.insert_body(RigidBodyBuilder::dynamic().can_sleep(false));
    let chassis_collider = world.insert_collider(
        ColliderBuilder::cuboid(hx, hy, hz)
            .collision_groups(groups)
            .friction(0.6)
            .mass_properties(MassProperties::new(
                Vector::new(com[0], com[1], com[2]),
                m,
                Vector::new(
                    m / 3.0 * (hy * hy + hz * hz),
                    m / 3.0 * (hx * hx + hz * hz),
                    m / 3.0 * (hx * hx + hy * hy),
                ),
            )),
        Some(chassis),
    );

    let w = &cfg.wheels;
    let s = &cfg.suspension;
    let spring_target = -s.travel - s.preload / s.stiffness;
    let part_mass = 0.5 * s.upright_mass;
    let ghost = |mass: f32| {
        ColliderBuilder::ball(0.03)
            .mass(mass)
            .collision_groups(InteractionGroups::none())
    };

    let mut handles = Vec::new();
    for corner in 0..4 {
        let x = if is_left(corner) { -0.5 } else { 0.5 } * w.track;
        let z = if is_front(corner) { -0.5 } else { 0.5 } * w.wheelbase;

        let strut = world.insert_body(RigidBodyBuilder::dynamic().can_sleep(false));
        world.insert_collider(ghost(part_mass), Some(strut));
        let suspension = PrismaticJointBuilder::new(Vector::Y)
            .local_anchor1(Vector::new(x, -w.mount_drop, z))
            .local_anchor2(Vector::ZERO)
            .limits([-s.travel, 0.0])
            .motor_model(MotorModel::ForceBased)
            .motor_position(spring_target, s.stiffness, s.damping)
            .motor_max_force(1.0e5);
        world
            .insert_multibody_joint(chassis, strut, suspension)
            .expect("rover is a tree");

        let knuckle = world.insert_body(RigidBodyBuilder::dynamic().can_sleep(false));
        world.insert_collider(ghost(part_mass), Some(knuckle));
        // About -Y, so a positive angle turns the wheel's front right.
        let steering = RevoluteJointBuilder::new(-Vector::Y)
            .limits([0.0, 0.0])
            .motor_model(MotorModel::ForceBased)
            .motor_position(
                0.0,
                cfg.steering.servo_stiffness,
                cfg.steering.servo_damping,
            )
            .motor_max_force(cfg.steering.servo_max_torque);
        world
            .insert_multibody_joint(strut, knuckle, steering)
            .expect("rover is a tree");

        let wheel = world.insert_body(RigidBodyBuilder::dynamic().can_sleep(false));
        let e = cfg.tire.edge_radius;
        // A solid disc's inertia, plus the motor and gearbox's about the axle.
        let (rr, ww) = (w.radius, w.width);
        let across = w.mass * (3.0 * rr * rr + ww * ww) / 12.0;
        let spin = 0.5 * w.mass * rr * rr + cfg.drive.armature;
        let wheel_collider = world.insert_collider(
            ColliderBuilder::round_cylinder(0.5 * w.width - e, w.radius - e, e)
                // The cylinder's axis is its Y; the axle is X.
                .rotation(Vector::new(0.0, 0.0, std::f32::consts::FRAC_PI_2))
                // In the cylinder's own frame: Y is its axis.
                .mass_properties(MassProperties::new(
                    Vector::ZERO,
                    w.mass,
                    Vector::new(across, spin, across),
                ))
                .friction(cfg.tire.friction)
                .friction_combine_rule(CoefficientCombineRule::Multiply)
                .collision_groups(groups),
            Some(wheel),
        );
        // About -X, so a positive rate rolls the rover forward (-Z).
        let axle = RevoluteJointBuilder::new(-Vector::X)
            .motor_model(MotorModel::ForceBased)
            .motor_velocity(0.0, cfg.drive.speed_gain)
            .motor_max_force(cfg.drive.max_torque);
        let axle = world.insert_impulse_joint(knuckle, wheel, axle);
        handles.push((strut, knuckle, wheel, wheel_collider, axle));
    }

    let root = *world.multibody_joints.rigid_body_link(chassis).unwrap();
    let mb = world
        .multibody_joints
        .get_multibody(root.multibody)
        .unwrap();
    let link = |h: RigidBodyHandle| {
        let id = world.multibody_joints.rigid_body_link(h).unwrap();
        assert_eq!(id.multibody, root.multibody);
        (id.id, mb.link(id.id).unwrap().assembly_id())
    };
    let corners: Vec<Corner> = handles
        .into_iter()
        .map(|(strut, knuckle, wheel, wheel_collider, axle)| {
            let (strut_link, strut_dof) = link(strut);
            let (knuckle_link, knuckle_dof) = link(knuckle);
            Corner {
                strut,
                knuckle,
                wheel,
                wheel_collider,
                axle,
                strut_link,
                knuckle_link,
                strut_dof,
                knuckle_dof,
            }
        })
        .collect();
    (
        chassis,
        chassis_collider,
        root.multibody,
        corners.try_into().expect("four corners"),
    )
}
