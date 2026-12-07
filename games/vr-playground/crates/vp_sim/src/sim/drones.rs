//! Unmanned flying patrol drones, carrier drone with weak points, slow
//! dodgeable/shootable stun orbs, and non-lethal wrist shield.
//!
//! All targets are unmanned machines (R1) and the player is never killed (R2):
//! losing all wrist-shield pips triggers a brief 3 s stun followed by full
//! shield restoration and wave restart.

use super::*;

const PATROL_SPEED: f32 = 1.8;
const CARRIER_SPEED: f32 = 1.2;
const BOB_AMPLITUDE: f32 = 0.16;
const BOB_FREQ: f32 = 2.2;
const ENGAGE_RANGE: f32 = 35.0;
const TELEGRAPH_DURATION: f32 = 1.0;
const ORB_SPEED: f32 = 3.5;
const ORB_TTL: f32 = 12.0;
const ORB_RADIUS: f32 = 0.18;
const HEAD_HIT_RADIUS: f32 = 0.32;
const STUN_DURATION: f32 = 3.0;
const PATROL_HIT_RADIUS: f32 = 0.28;
const WEAK_POINT_HIT_RADIUS: f32 = 0.18;
const YAW_TURN_RATE: f32 = 6.0;

/// Carrier weak points in the carrier drone's local frame (-Z forward).
const CARRIER_WEAK_POINTS: [Vec3; 3] = [
    Vec3::new(-0.55, -0.05, -0.15),
    Vec3::new(0.55, -0.05, -0.15),
    Vec3::new(0.0, 0.28, -0.25),
];

/// Visual description of an unmanned drone (patrol or carrier).
#[derive(Clone, Debug, PartialEq)]
pub struct DroneView {
    pub pose: Pose,
    pub vel: Vec3,
    pub is_carrier: bool,
    pub telegraph: f32,
    pub weak_points: Vec<Vec3>,
    pub hp: u32,
}

/// Visual description of an incoming stun orb.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StunOrbView {
    pub pos: Vec3,
    pub radius: f32,
}

#[derive(Clone, Debug)]
struct Drone {
    waypoints: Vec<Vec3>,
    next_wp: usize,
    base_pos: Vec3,
    vel: Vec3,
    yaw: f32,
    bob_phase: f32,
    is_carrier: bool,
    hp: u32,
    weak_alive: [bool; 3],
    alive: bool,
    fire_interval: f32,
    cooldown: f32,
    telegraphing: bool,
    telegraph: f32,
}

impl Drone {
    fn world_pos(&self) -> Vec3 {
        self.base_pos + Vec3::Y * (BOB_AMPLITUDE * self.bob_phase.sin())
    }

    fn pose(&self) -> Pose {
        Pose::new(self.world_pos(), crate::facing(self.yaw))
    }

    fn speed(&self) -> f32 {
        if self.is_carrier {
            CARRIER_SPEED
        } else {
            PATROL_SPEED
        }
    }

    fn weak_point_world(&self, wp_idx: usize) -> Vec3 {
        self.pose().apply(CARRIER_WEAK_POINTS[wp_idx])
    }

    fn live_weak_points(&self) -> Vec<Vec3> {
        if !self.is_carrier {
            return Vec::new();
        }
        let pose = self.pose();
        CARRIER_WEAK_POINTS
            .iter()
            .enumerate()
            .filter(|(k, _)| self.weak_alive[*k])
            .map(|(_, &local)| pose.apply(local))
            .collect()
    }
}

#[derive(Clone, Copy, Debug)]
struct StunOrb {
    pos: Vec3,
    vel: Vec3,
    ttl: f32,
}

#[derive(Clone, Debug, Default)]
pub(super) struct DroneState {
    drones: Vec<Drone>,
    orbs: Vec<StunOrb>,
}

impl Sim {
    /// Spawns an unmanned patrol drone (`hp = 3`) flying along `waypoints`.
    pub fn spawn_patrol_drone(&mut self, waypoints: &[Vec3], fire_interval: f32) -> usize {
        self.spawn_drone_inner(waypoints, fire_interval, false)
    }

    /// Spawns a heavy unmanned carrier drone with 3 shootable weak points.
    pub fn spawn_carrier_drone(&mut self, waypoints: &[Vec3], fire_interval: f32) -> usize {
        self.spawn_drone_inner(waypoints, fire_interval, true)
    }

    fn spawn_drone_inner(
        &mut self,
        waypoints: &[Vec3],
        fire_interval: f32,
        is_carrier: bool,
    ) -> usize {
        let wps = if waypoints.is_empty() {
            vec![Vec3::new(0.0, 2.5, -5.0)]
        } else {
            waypoints.to_vec()
        };
        let start = wps[0];
        let next_wp = if wps.len() > 1 { 1 } else { 0 };
        let initial_yaw = yaw_toward(start, self.head.position).unwrap_or(0.0);
        let idx = self.drones.drones.len();
        self.drones.drones.push(Drone {
            waypoints: wps,
            next_wp,
            base_pos: start,
            vel: Vec3::ZERO,
            yaw: initial_yaw,
            bob_phase: 0.7 * idx as f32,
            is_carrier,
            hp: 3,
            weak_alive: [true; 3],
            alive: true,
            fire_interval: fire_interval.max(0.1),
            cooldown: 0.0,
            telegraphing: false,
            telegraph: 0.0,
        });
        idx
    }

    /// Clears all drones and active stun orbs.
    pub fn clear_drones(&mut self) {
        self.drones.drones.clear();
        self.drones.orbs.clear();
    }

    /// Number of currently active (undestroyed) drones.
    pub fn active_drone_count(&self) -> usize {
        self.drones.drones.iter().filter(|d| d.alive).count()
    }

    /// Current wrist shield pips remaining.
    pub fn shield(&self) -> u32 {
        self.gun_game.shield
    }

    /// Sets the wrist shield pips (raising `max_shield` if `shield` exceeds it).
    pub fn set_shield(&mut self, shield: u32) {
        if shield > self.gun_game.max_shield {
            self.gun_game.max_shield = shield;
        }
        self.gun_game.shield = shield;
    }

    pub(super) fn step_drones(&mut self, dt: f32) {
        let head_pos = self.head.position;
        let stunned = self.stun_timer > 0.0;

        // Advance drone patrol motion, bobbing, yaw tracking, and firing telegraphs.
        let mut new_orbs = Vec::new();
        for (idx, d) in self.drones.drones.iter_mut().enumerate() {
            if !d.alive {
                continue;
            }
            let horiz_vel = step_waypoints(d, dt);
            d.bob_phase += BOB_FREQ * dt;
            let bob_vel = BOB_AMPLITUDE * BOB_FREQ * d.bob_phase.cos();
            d.vel = horiz_vel + Vec3::Y * bob_vel;
            let pos = d.world_pos();
            let dist = (head_pos - pos).length();
            if dist <= ENGAGE_RANGE
                && let Some(target_yaw) = yaw_toward(pos, head_pos)
            {
                let alpha = 1.0 - (-YAW_TURN_RATE * dt).exp();
                d.yaw = wrap(d.yaw + wrap(target_yaw - d.yaw) * alpha);
            }

            if stunned {
                continue;
            }

            if d.telegraphing {
                d.telegraph += dt / TELEGRAPH_DURATION;
                if d.telegraph >= 1.0 {
                    let dir = (head_pos - pos).normalize_or_zero();
                    let dir = if dir == Vec3::ZERO { Vec3::NEG_Z } else { dir };
                    new_orbs.push(StunOrb {
                        pos,
                        vel: dir * ORB_SPEED,
                        ttl: ORB_TTL,
                    });
                    self.events.push(Event::DroneShot {
                        drone: idx,
                        at: pos,
                    });
                    d.telegraph = 0.0;
                    d.telegraphing = false;
                    d.cooldown = d.fire_interval;
                }
            } else {
                d.cooldown = (d.cooldown - dt).max(0.0);
                if d.cooldown <= 0.0 && dist <= ENGAGE_RANGE {
                    d.telegraphing = true;
                    d.telegraph = 0.0;
                    self.events.push(Event::DroneTelegraph {
                        drone: idx,
                        at: pos,
                    });
                }
            }
        }
        self.drones.orbs.extend(new_orbs);

        // Handle stun recovery timer if currently stunned.
        if stunned {
            self.stun_timer = (self.stun_timer - dt).max(0.0);
            if self.stun_timer <= 0.0 {
                self.gun_game.shield = self.gun_game.max_shield;
                self.gun_game.stunned = false;
                self.drones.orbs.clear();
                // Restore supplies and revive all drones in the active wave (`P22`).
                self.backpack = self.backpack.max(super::BACKPACK_START);
                for idx in 0..self.props.len() {
                    let p = &self.props[idx];
                    if p.spawn.station == crate::area::GUN_STATION
                        && self.is(idx, crate::model::Model::Magazine)
                        && !p.stashed
                        && p.held_by.is_none()
                        && p.seated.is_none()
                        && p.pocket.is_none()
                        && p.rounds == 0
                    {
                        self.hide(idx);
                    }
                }
                for d in &mut self.drones.drones {
                    d.alive = true;
                    d.base_pos = d.waypoints[0];
                    d.next_wp = if d.waypoints.len() > 1 { 1 } else { 0 };
                    d.vel = Vec3::ZERO;
                    d.hp = 3;
                    d.weak_alive = [true; 3];
                    d.telegraphing = false;
                    d.telegraph = 0.0;
                    d.cooldown = d.fire_interval;
                }
            }
            return;
        }

        // Step active stun orbs, checking solid cover walls and wrist-shield hits.
        let mut i = 0;
        let mut trigger_stun = false;
        let fixed_filter = QueryFilter::only_fixed();
        while i < self.drones.orbs.len() {
            let old_pos = self.drones.orbs[i].pos;
            let step = self.drones.orbs[i].vel * dt;
            let step_len = step.length();
            let hit_wall = if step_len > 1e-5 {
                let ray = Ray::new(rv(old_pos), rv(step / step_len));
                self.world
                    .cast_ray(&ray, step_len + ORB_RADIUS * 0.5, true, fixed_filter)
                    .is_some()
            } else {
                false
            };
            if hit_wall {
                self.drones.orbs.swap_remove(i);
                continue;
            }
            let orb = &mut self.drones.orbs[i];
            orb.pos = old_pos + step;
            orb.ttl -= dt;
            let hit_head = (orb.pos - head_pos).length() <= HEAD_HIT_RADIUS;
            let expired = orb.ttl <= 0.0;
            if hit_head {
                self.drones.orbs.swap_remove(i);
                if self.stun_timer <= 0.0 {
                    self.gun_game.shield = self.gun_game.shield.saturating_sub(1);
                    let remaining = self.gun_game.shield;
                    self.events.push(Event::ShieldHit { remaining });
                    if remaining == 0 {
                        self.events.push(Event::PlayerStunned);
                        self.gun_game.stunned = true;
                        self.stun_timer = STUN_DURATION;
                        trigger_stun = true;
                        break;
                    }
                }
            } else if expired {
                self.drones.orbs.swap_remove(i);
            } else {
                i += 1;
            }
        }
        if trigger_stun {
            self.drones.orbs.clear();
        }
    }

    pub(super) fn on_shot_drones(&mut self, from: Vec3, dir: Vec3, max_dist: f32) -> Option<f32> {
        let dir = dir.normalize_or_zero();
        if dir == Vec3::ZERO {
            return None;
        }

        enum ShotTarget {
            Orb(usize, Vec3),
            CarrierWeakPoint(usize, usize, Vec3),
            Patrol(usize, Vec3),
        }

        let mut best: Option<(f32, ShotTarget)> = None;

        for (idx, orb) in self.drones.orbs.iter().enumerate() {
            if let Some(t) = ray_sphere(from, dir, max_dist, orb.pos, ORB_RADIUS)
                && best.as_ref().is_none_or(|(bt, _)| t < *bt)
            {
                best = Some((t, ShotTarget::Orb(idx, orb.pos)));
            }
        }

        for (drone_idx, d) in self.drones.drones.iter().enumerate() {
            if !d.alive || !d.is_carrier {
                continue;
            }
            for wp_idx in 0..CARRIER_WEAK_POINTS.len() {
                if !d.weak_alive[wp_idx] {
                    continue;
                }
                let wp_pos = d.weak_point_world(wp_idx);
                if let Some(t) = ray_sphere(from, dir, max_dist, wp_pos, WEAK_POINT_HIT_RADIUS)
                    && best.as_ref().is_none_or(|(bt, _)| t < *bt)
                {
                    best = Some((t, ShotTarget::CarrierWeakPoint(drone_idx, wp_idx, wp_pos)));
                }
            }
        }

        for (drone_idx, d) in self.drones.drones.iter().enumerate() {
            if !d.alive || d.is_carrier {
                continue;
            }
            let pos = d.world_pos();
            if let Some(t) = ray_sphere(from, dir, max_dist, pos, PATROL_HIT_RADIUS)
                && best.as_ref().is_none_or(|(bt, _)| t < *bt)
            {
                best = Some((t, ShotTarget::Patrol(drone_idx, pos)));
            }
        }

        let (t, target) = best?;
        match target {
            ShotTarget::Orb(idx, at) => {
                self.drones.orbs.swap_remove(idx);
                self.events.push(Event::OrbShot { at });
            }
            ShotTarget::CarrierWeakPoint(drone_idx, wp_idx, wp_pos) => {
                let (remaining, carrier_pos) = {
                    let d = &mut self.drones.drones[drone_idx];
                    d.weak_alive[wp_idx] = false;
                    let rem = d.weak_alive.iter().filter(|&&a| a).count() as u32;
                    d.hp = rem;
                    if rem == 0 {
                        d.alive = false;
                    }
                    (rem, d.world_pos())
                };
                self.spawn_debris_burst(wp_pos, [235, 145, 45], 4, crate::area::GUN_STATION);
                self.events.push(Event::CarrierWeakPoint {
                    remaining,
                    at: wp_pos,
                });
                if remaining == 0 {
                    self.spawn_debris_burst(
                        carrier_pos,
                        [92, 100, 114],
                        8,
                        crate::area::GUN_STATION,
                    );
                    self.events
                        .push(Event::CarrierDestroyed { at: carrier_pos });
                }
            }
            ShotTarget::Patrol(drone_idx, at) => {
                let hp = {
                    let d = &mut self.drones.drones[drone_idx];
                    d.hp = d.hp.saturating_sub(1);
                    if d.hp == 0 {
                        d.alive = false;
                    }
                    d.hp
                };
                if hp > 0 {
                    self.events.push(Event::DroneHit {
                        drone: drone_idx,
                        hp,
                    });
                } else {
                    self.spawn_debris_burst(at, [110, 120, 134], 5, crate::area::GUN_STATION);
                    self.events.push(Event::DroneDestroyed {
                        drone: drone_idx,
                        at,
                    });
                }
            }
        }
        Some(t)
    }

    pub(super) fn reset_drones(&mut self, station: usize) {
        if station == crate::area::GUN_STATION {
            self.drones.drones.clear();
            self.drones.orbs.clear();
            self.stun_timer = 0.0;
            self.gun_game.stunned = false;
            self.gun_game.shield = self.gun_game.max_shield;
        }
    }

    pub fn drone_views(&self) -> Vec<DroneView> {
        self.drones
            .drones
            .iter()
            .filter(|d| d.alive)
            .map(|d| DroneView {
                pose: d.pose(),
                vel: d.vel,
                is_carrier: d.is_carrier,
                telegraph: d.telegraph.clamp(0.0, 1.0),
                weak_points: d.live_weak_points(),
                hp: d.hp,
            })
            .collect()
    }

    pub fn stun_orb_views(&self) -> Vec<StunOrbView> {
        self.drones
            .orbs
            .iter()
            .map(|o| StunOrbView {
                pos: o.pos,
                radius: ORB_RADIUS,
            })
            .collect()
    }

    pub fn is_player_stunned(&self) -> bool {
        self.stun_timer > 0.0 || self.gun_game.stunned
    }
}

fn step_waypoints(d: &mut Drone, dt: f32) -> Vec3 {
    if d.waypoints.len() <= 1 || dt <= 0.0 {
        return Vec3::ZERO;
    }
    let speed = d.speed();
    let target = d.waypoints[d.next_wp];
    let delta = target - d.base_pos;
    let dist = delta.length();
    let step = speed * dt;
    if dist <= step || dist < 1e-4 {
        d.base_pos = target;
        d.next_wp = (d.next_wp + 1) % d.waypoints.len();
        if dist < 1e-4 { Vec3::ZERO } else { delta / dt }
    } else {
        let dir = delta / dist;
        d.base_pos += dir * step;
        dir * speed
    }
}

fn yaw_toward(from: Vec3, to: Vec3) -> Option<f32> {
    let dx = to.x - from.x;
    let dz = to.z - from.z;
    if dx * dx + dz * dz < 1e-4 {
        None
    } else {
        Some(dx.atan2(-dz))
    }
}

fn ray_sphere(from: Vec3, dir: Vec3, max_dist: f32, center: Vec3, radius: f32) -> Option<f32> {
    let oc = from - center;
    let b = oc.dot(dir);
    let c = oc.length_squared() - radius * radius;
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    let sqrt_d = disc.sqrt();
    let t0 = -b - sqrt_d;
    let t1 = -b + sqrt_d;
    let t = if t0 >= 0.0 {
        t0
    } else if t1 >= 0.0 {
        t1
    } else {
        return None;
    };
    (t <= max_dist).then_some(t)
}
