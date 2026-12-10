//! Hits, from any weapon: one path every shot ends on, so nothing is ever
//! struck in silence.
//!
//! A bullet, an arrow (plain, burning or roped) meeting anything (a prop,
//! a fixture, the room) calls [`Sim::impact`]: an [`Event::Impact`] (its
//! sound), a puff of sparks where it struck ([`Sim::impact_views`]), and a
//! knock for anything loose. Things with a reaction of their own add it
//! on top: balloons pop to any weapon, the whiteboard takes a mark, and
//! the existing ones (padlocks, breakables, beacons, drones) keep theirs.
//! Characters are never hit: shots pass through them.

use super::*;

/// The most puffs of sparks shown at once (the oldest go first).
pub const MAX_IMPACTS: usize = 16;
/// How long a puff of sparks lasts, s.
pub const IMPACT_LIFE: f32 = 0.35;
/// How hard a bullet knocks what it hits, N·s.
pub const BULLET_KNOCK: f32 = 1.5;

/// What struck.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HitKind {
    Bullet,
    Arrow,
    FireArrow,
    RopeArrow,
}

impl HitKind {
    pub const ALL: [HitKind; 4] = [
        HitKind::Bullet,
        HitKind::Arrow,
        HitKind::FireArrow,
        HitKind::RopeArrow,
    ];
}

/// A puff of sparks where something was hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImpactView {
    pub at: Vec3,
    /// Back out of the surface, toward where the shot came from.
    pub normal: Vec3,
    pub kind: HitKind,
    /// How far through its life, 0..1.
    pub age: f32,
    /// A seed for its sparks' scatter.
    pub seed: u32,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Impact {
    at: Vec3,
    normal: Vec3,
    kind: HitKind,
    t: f32,
    seed: u32,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Impacts {
    live: VecDeque<Impact>,
    count: u32,
}

impl Sim {
    /// A hit by `kind` at `at`, travelling along `dir`, knocking with
    /// `force` (N·s) whatever loose thing it struck (`struck`, or the room).
    pub(super) fn impact(
        &mut self,
        kind: HitKind,
        at: Vec3,
        dir: Vec3,
        force: f32,
        struck: Option<usize>,
    ) {
        let dir = dir.normalize_or(Vec3::NEG_Z);
        if let Some(i) = struck {
            let b = &mut self.world.bodies[self.props[i].body];
            if b.is_dynamic() && self.props[i].held_by.is_none() {
                b.apply_impulse_at_point(rv(dir * force), rv(at), true);
            }
            if self.is(i, Model::Balloon) && !self.props[i].stashed {
                self.pop_balloon(i);
            }
        } else {
            self.mark_board(at);
        }
        let fx = &mut self.impacts;
        fx.count = fx.count.wrapping_add(1);
        if fx.live.len() >= MAX_IMPACTS {
            fx.live.pop_front();
        }
        fx.live.push_back(Impact {
            at,
            normal: -dir,
            kind,
            t: 0.0,
            seed: fx.count.wrapping_mul(2_654_435_761),
        });
        self.events.push(Event::Impact {
            at,
            kind,
            hit: struck,
            force,
        });
    }

    /// The sparks age and go.
    pub(super) fn age_impacts(&mut self, dt: f32) {
        let live = &mut self.impacts.live;
        for i in live.iter_mut() {
            i.t += dt;
        }
        while live.front().is_some_and(|i| i.t >= IMPACT_LIFE) {
            live.pop_front();
        }
    }

    /// The puffs of sparks now.
    pub fn impact_views(&self) -> Vec<ImpactView> {
        self.impacts
            .live
            .iter()
            .map(|i| ImpactView {
                at: i.at,
                normal: i.normal,
                kind: i.kind,
                age: (i.t / IMPACT_LIFE).clamp(0.0, 1.0),
                seed: i.seed,
            })
            .collect()
    }

    /// A hit on the whiteboard's face leaves a small dark cross.
    fn mark_board(&mut self, at: Vec3) {
        if !self.playground {
            return;
        }
        let board = room::BOARD;
        let (uv, d) = board.local(at);
        if d.abs() > 0.03 || !board.contains(uv) {
            return;
        }
        for k in [Vec2::new(0.008, 0.008), Vec2::new(0.008, -0.008)] {
            self.strokes.push(Stroke {
                color: [36, 38, 46],
                points: vec![uv - k, uv + k],
                length: 2.0 * k.length(),
                top_speed: 0.0,
            });
        }
        self.ink_rev += 1;
        self.trim_ink();
    }

    /// A shot of `kind` from `from` along `dir`, with no weapon in hand: a
    /// bullet goes as the pistol's does; an arrow (a spare one, put in the
    /// air at `from`) flies as one loosed from a full draw. For the hit
    /// tests and pictures. False if there is no arrow of that kind to fly.
    /// A bullet's events are in [`Sim::events`] at once, before the next
    /// step clears them.
    pub fn shoot(&mut self, kind: HitKind, from: Vec3, dir: Vec3) -> bool {
        let dir = dir.normalize_or(Vec3::NEG_Z);
        if kind == HitKind::Bullet {
            self.bullet(from, dir, None);
            return true;
        }
        let model = if kind == HitKind::RopeArrow {
            Model::RopeArrow
        } else {
            Model::Arrow
        };
        // The last spares, so a test aiming at the first of each still has
        // something to shoot with.
        let arrow = (0..self.props.len()).rev().find(|&i| {
            let p = &self.props[i];
            self.is(i, model)
                && p.held_by.is_none()
                && !matches!(p.arrow, Some(archery::Arrow::Nocked { .. }))
        });
        let bow = (0..self.props.len())
            .rev()
            .find(|&i| self.is(i, Model::Bow));
        let (Some(a), Some(bow)) = (arrow, bow) else {
            return false;
        };
        let p = &mut self.props[a];
        p.stashed = false;
        p.pocket = None;
        p.arrow = Some(archery::Arrow::Flying {
            v: dir * model::ARROW_SPEED,
            from,
            bow,
        });
        p.shot_at = self.steps;
        let pose = Pose::new(from, Quat::from_rotation_arc(Vec3::NEG_Z, dir));
        let b = &mut self.world.bodies[p.body];
        b.set_body_type(RigidBodyType::KinematicPositionBased, true);
        b.set_position(to_r(pose), true);
        self.world.colliders[p.collider].set_collision_groups(InteractionGroups::none());
        if kind == HitKind::FireArrow {
            self.light_arrow(a);
        }
        true
    }
}
