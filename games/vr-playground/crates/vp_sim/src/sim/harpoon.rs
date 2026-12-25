//! Station 11, the harpoon tower: a grappling hook that bites only in the
//! marked anchor plates.
//!
//! The trigger of a held harpoon fires its hook along the tube. In flight
//! it falls a little and stops at the first thing a ray from it meets: in
//! an anchor plate it holds (`Event::Hooked`, and the game pulls you up
//! to that plate's platform, then calls `let_go_hook`); anywhere else it
//! glances off and reels back in (`Event::HookRefused`). Past its line's
//! length it reels back too.

use super::*;

/// The hook's speed leaving the tube, and reeling back in, m/s.
const HOOK_SPEED: f32 = 40.0;
const REEL_SPEED: f32 = 30.0;
/// Its line's length, m.
pub const HOOK_LINE: f32 = 25.0;

/// The hook, while it is out of its tube.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Hook {
    gun: usize,
    at: Vec3,
    /// Which way it points (its -Z).
    dir: Vec3,
    state: HookState,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum HookState {
    Flying {
        v: Vec3,
    },
    /// In anchor plate `k` of the level's.
    Holding(usize),
    Reeling,
}

/// Where a hook is, for drawing it and its line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HookView {
    /// The harpoon's tube mouth, where the line starts.
    pub from: Vec3,
    /// The hook, pointing along its -Z.
    pub pose: Pose,
    pub holding: bool,
}

/// Which of `anchors` a hook at `at` is in.
fn anchor_at(anchors: &[room::Anchor], at: Vec3) -> Option<usize> {
    anchors.iter().position(|a| {
        let d = at - a.plate;
        d.dot(a.normal).abs() < 0.05
            && (d - a.normal * d.dot(a.normal)).abs().max_element() < room::ANCHOR_HALF + 0.02
    })
}

/// Where a hook fired now would go: its path, and whether it would hold
/// (and in which plate).
#[derive(Clone, Debug, PartialEq)]
pub struct HookAim {
    pub points: Vec<Vec3>,
    pub anchor: Option<usize>,
}

impl Sim {
    /// The path a hook from the harpoon in hand `h` would take, while its
    /// hook is in the tube.
    pub fn hook_aim(&self, h: usize) -> Option<HookAim> {
        let gun = self
            .holding(h)
            .filter(|&p| self.props[p].spawn.kind == PropKind::Model(Model::Harpoon))?;
        if self.hook.is_some() {
            return None;
        }
        let pose = self.prop_pose(gun);
        let mut at = pose.apply(model::HARPOON_MUZZLE);
        let mut v = pose.rotation * Vec3::NEG_Z * HOOK_SPEED;
        let start = at;
        let dt = 1.0 / 60.0;
        let filter = QueryFilter::new()
            .groups(groups(Group::ALL, Group::ALL ^ G_HAND))
            .exclude_collider(self.props[gun].collider);
        let mut points = vec![at];
        while (at - start).length() < HOOK_LINE {
            v += GRAVITY * dt;
            let step = v * dt;
            let len = step.length();
            if let Some((_, toi)) =
                self.world
                    .cast_ray(&Ray::new(rv(at), rv(step / len)), len, true, filter)
            {
                let hit = at + step / len * toi;
                points.push(hit);
                return Some(HookAim {
                    points,
                    anchor: anchor_at(&self.anchors, hit),
                });
            }
            at += step;
            points.push(at);
        }
        Some(HookAim {
            points,
            anchor: None,
        })
    }

    /// The hook out of harpoon `gun`'s tube, if it is.
    pub fn hook(&self) -> Option<HookView> {
        let h = self.hook?;
        let from = self.prop_pose(h.gun).apply(model::HARPOON_MUZZLE);
        Some(HookView {
            from,
            pose: Pose::new(h.at, Quat::from_rotation_arc(Vec3::NEG_Z, h.dir)),
            holding: matches!(h.state, HookState::Holding(_)),
        })
    }

    /// The level's anchor plates.
    pub fn anchors(&self) -> &[room::Anchor] {
        &self.anchors
    }

    /// Which anchor the hook holds.
    pub fn hooked(&self) -> Option<usize> {
        match self.hook?.state {
            HookState::Holding(k) => Some(k),
            _ => None,
        }
    }

    /// Lets the hook go from its plate: it reels back in.
    pub fn let_go_hook(&mut self) {
        if let Some(h) = &mut self.hook {
            h.state = HookState::Reeling;
        }
    }

    /// The harpoons in hand fire, and the hook flies, holds or reels.
    pub(super) fn harpoon(&mut self, dt: f32) {
        for h in 0..2 {
            let Some(gun) = self
                .holding(h)
                .filter(|&p| self.props[p].spawn.kind == PropKind::Model(Model::Harpoon))
            else {
                continue;
            };
            let hand = &mut self.hands[h];
            let pull = hand.trigger >= 0.75 && !hand.trigger_pulled;
            if hand.trigger >= 0.75 {
                hand.trigger_pulled = true;
            } else if hand.trigger < 0.4 {
                hand.trigger_pulled = false;
            }
            if pull && self.hook.is_none() {
                let pose = self.prop_pose(gun);
                let dir = pose.rotation * Vec3::NEG_Z;
                self.hook = Some(Hook {
                    gun,
                    at: pose.apply(model::HARPOON_MUZZLE),
                    dir,
                    state: HookState::Flying {
                        v: dir * HOOK_SPEED + self.prop_velocity(gun),
                    },
                });
                self.hands[h].buzz = 1.0;
                self.events.push(Event::HookOut { hand: h });
            }
        }
        let Some(mut hook) = self.hook else { return };
        // Let go of the harpoon: the hook comes home with it.
        if self.props[hook.gun].held_by.is_none() {
            self.hook = None;
            return;
        }
        let mouth = self.prop_pose(hook.gun).apply(model::HARPOON_MUZZLE);
        match hook.state {
            HookState::Flying { v } => {
                let v2 = v + GRAVITY * dt;
                let step = v2 * dt;
                let len = step.length();
                let filter = QueryFilter::new()
                    .groups(groups(Group::ALL, Group::ALL ^ G_HAND))
                    .exclude_collider(self.props[hook.gun].collider);
                let hit =
                    self.world
                        .cast_ray(&Ray::new(rv(hook.at), rv(step / len)), len, true, filter);
                if let Some((_, toi)) = hit {
                    let at = hook.at + step / len * toi;
                    hook.at = at;
                    let anchor = anchor_at(&self.anchors, at);
                    let distance = (at - mouth).length();
                    if let Some(k) = anchor {
                        hook.state = HookState::Holding(k);
                        hook.dir = -self.anchors[k].normal;
                        self.events.push(Event::Hooked {
                            anchor: k,
                            distance,
                        });
                    } else {
                        hook.state = HookState::Reeling;
                        self.events.push(Event::HookRefused { at, distance });
                    }
                    if let Some(h) = self.props[hook.gun].held_by {
                        self.hands[h].buzz = self.hands[h].buzz.max(0.7);
                    }
                } else {
                    hook.at += step;
                    hook.dir = v2 / v2.length();
                    hook.state = HookState::Flying { v: v2 };
                    if (hook.at - mouth).length() > HOOK_LINE {
                        hook.state = HookState::Reeling;
                        self.events.push(Event::HookRefused {
                            at: hook.at,
                            distance: HOOK_LINE,
                        });
                    }
                }
            }
            HookState::Holding(_) => {
                // The line pulls on the hand.
                if let Some(h) = self.props[hook.gun].held_by {
                    self.hands[h].buzz = self.hands[h].buzz.max(0.15);
                }
            }
            HookState::Reeling => {
                let to = mouth - hook.at;
                let d = to.length();
                if d < REEL_SPEED * dt + 0.02 {
                    self.hook = None;
                    self.events.push(Event::Reeled);
                    return;
                }
                hook.at += to / d * REEL_SPEED * dt;
                hook.dir = -to / d;
            }
        }
        self.hook = Some(hook);
    }
}
