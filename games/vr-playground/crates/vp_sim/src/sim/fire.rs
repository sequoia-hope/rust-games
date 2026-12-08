//! Flaming arrows, fire sources, spreading ignition, and burnt collapse.

use super::*;

/// Seconds an arrow tip must stay in heat to catch fire.
const ARROW_IGNITE_TIME: f32 = 0.5;
/// Seconds a burning arrow stays lit.
const ARROW_FLAME_DURATION: f32 = 20.0;
/// Extra reach beyond a fire source's radius for igniting an arrow tip, m.
const SOURCE_ARROW_MARGIN: f32 = 0.12;
/// Distance from a burning flammable prop to ignite an arrow tip, m.
const FLAMMABLE_ARROW_REACH: f32 = 0.35;
/// Distance from a flaming arrow hit to ignite a flammable prop, m.
const ARROW_HIT_IGNITE_RADIUS: f32 = 0.3;
/// Seconds a burning flammable takes before spreading fire to neighbors.
const FIRE_SPREAD_TIME: f32 = 1.5;
/// Maximum distance fire spreads between flammable props, m.
const FIRE_SPREAD_RADIUS: f32 = 1.0;

/// Visual description of an active flame for the renderer and audio loops.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlameView {
    pub pos: Vec3,
    pub radius: f32,
    pub scale: f32,
}

#[derive(Clone, Copy, Debug)]
struct FireSource {
    pos: Vec3,
    radius: f32,
    active: bool,
}

#[derive(Clone, Copy, Debug)]
struct ArrowFire {
    arrow: usize,
    heat_time: f32,
    flame_left: f32,
}

#[derive(Clone, Copy, Debug)]
struct Flammable {
    prop: usize,
    collapse_time: f32,
    beacon: Option<usize>,
    burning: bool,
    collapsed: bool,
    burn_time: f32,
    spread_timer: f32,
    beacon_source: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct FireState {
    sources: Vec<FireSource>,
    arrows: Vec<ArrowFire>,
    flammables: Vec<Flammable>,
}

impl Sim {
    /// Registers a world fire source (e.g., brazier, campfire, lit beacon) and
    /// returns its handle index.
    pub fn add_fire_source(&mut self, pos: Vec3, radius: f32, active: bool) -> usize {
        let idx = self.fire.sources.len();
        self.fire.sources.push(FireSource {
            pos,
            radius: radius.max(0.01),
            active,
        });
        idx
    }

    /// Turns an existing fire source on or off.
    pub fn set_fire_source_active(&mut self, idx: usize, active: bool) {
        if let Some(src) = self.fire.sources.get_mut(idx) {
            src.active = active;
        }
    }

    /// Registers prop `prop` as flammable. When `beacon` is `None`, it blackens
    /// and collapses after `collapse_time` seconds; when `Some(b)`, lighting it
    /// emits `Event::BeaconLit { beacon: b }` and creates a permanent flame.
    pub fn register_flammable(&mut self, prop: usize, collapse_time: f32, beacon: Option<usize>) {
        if prop >= self.props.len() {
            return;
        }
        if let Some(existing) = self.fire.flammables.iter_mut().find(|f| f.prop == prop) {
            existing.collapse_time = collapse_time.max(0.0);
            existing.beacon = beacon;
            existing.burning = false;
            existing.collapsed = false;
            existing.burn_time = 0.0;
            existing.spread_timer = 0.0;
            if let Some(src) = existing.beacon_source {
                self.set_fire_source_active(src, false);
            }
            return;
        }
        self.fire.flammables.push(Flammable {
            prop,
            collapse_time: collapse_time.max(0.0),
            beacon,
            burning: false,
            collapsed: false,
            burn_time: 0.0,
            spread_timer: 0.0,
            beacon_source: None,
        });
    }

    /// Sets arrow `a` alight, as if held in a fire long enough.
    pub(super) fn light_arrow(&mut self, a: usize) {
        let slot = self.ensure_arrow_fire_slot(a);
        let af = &mut self.fire.arrows[slot];
        af.heat_time = 0.0;
        af.flame_left = ARROW_FLAME_DURATION;
        self.events.push(Event::ArrowIgnite { arrow: a });
    }

    /// Whether arrow `arrow` is currently burning.
    /// Sets flammable prop `prop` alight, as a flaming arrow would: for
    /// staging a scene (pictures, tests). Does nothing to a prop that
    /// cannot burn.
    pub fn stage_ignite(&mut self, prop: usize) {
        if let Some(idx) = self.fire.flammables.iter().position(|f| f.prop == prop) {
            self.ignite_flammable(idx);
        }
    }

    pub fn is_arrow_burning(&self, arrow: usize) -> bool {
        self.fire
            .arrows
            .iter()
            .any(|af| af.arrow == arrow && af.flame_left > 0.0)
    }

    /// Whether flammable prop `prop` is currently burning.
    pub fn is_prop_burning(&self, prop: usize) -> bool {
        self.fire
            .flammables
            .iter()
            .any(|f| f.prop == prop && f.burning)
    }

    /// Whether flammable prop `prop` has burned down and collapsed.
    pub fn is_prop_collapsed(&self, prop: usize) -> bool {
        self.fire
            .flammables
            .iter()
            .any(|f| f.prop == prop && f.collapsed)
    }

    fn ensure_arrow_fire_slot(&mut self, arrow: usize) -> usize {
        if let Some(idx) = self.fire.arrows.iter().position(|af| af.arrow == arrow) {
            return idx;
        }
        let idx = self.fire.arrows.len();
        self.fire.arrows.push(ArrowFire {
            arrow,
            heat_time: 0.0,
            flame_left: 0.0,
        });
        idx
    }

    fn point_in_heat_for_arrow(&self, tip: Vec3) -> bool {
        for src in &self.fire.sources {
            if src.active && (tip - src.pos).length() <= src.radius + SOURCE_ARROW_MARGIN {
                return true;
            }
        }
        for f in &self.fire.flammables {
            if !f.burning || f.collapsed || self.props[f.prop].stashed {
                continue;
            }
            let center = self.prop_pose(f.prop).position;
            if (tip - center).length() <= FLAMMABLE_ARROW_REACH {
                return true;
            }
            let c = &self.world.colliders[self.props[f.prop].collider];
            if c.shape().distance_to_point(c.position(), rv(tip), true) <= FLAMMABLE_ARROW_REACH {
                return true;
            }
        }
        false
    }

    fn ignite_flammable(&mut self, idx: usize) {
        let (prop, beacon, existing_src) = {
            let f = &mut self.fire.flammables[idx];
            if f.burning || f.collapsed {
                return;
            }
            f.burning = true;
            f.burn_time = 0.0;
            f.spread_timer = 0.0;
            (f.prop, f.beacon, f.beacon_source)
        };
        self.events.push(Event::Ignite { prop });
        if let Some(b) = beacon {
            self.events.push(Event::BeaconLit { beacon: b });
            if let Some(src_idx) = existing_src {
                self.set_fire_source_active(src_idx, true);
            } else {
                let pose = self.prop_pose(prop);
                let flame_pos = if self.is(prop, Model::Beacon) {
                    pose.apply(Vec3::Y * 0.45)
                } else {
                    pose.position + Vec3::Y * 0.2
                };
                let src_idx = self.add_fire_source(flame_pos, 0.38, true);
                self.fire.flammables[idx].beacon_source = Some(src_idx);
            }
        }
    }

    fn flammables_within(&self, a_prop: usize, b_prop: usize, max_dist: f32) -> bool {
        let pos_a = self.prop_pose(a_prop).position;
        let pos_b = self.prop_pose(b_prop).position;
        if (pos_a - pos_b).length() <= max_dist {
            return true;
        }
        let col_a = &self.world.colliders[self.props[a_prop].collider];
        if col_a
            .shape()
            .distance_to_point(col_a.position(), rv(pos_b), true)
            <= max_dist
        {
            return true;
        }
        let col_b = &self.world.colliders[self.props[b_prop].collider];
        col_b
            .shape()
            .distance_to_point(col_b.position(), rv(pos_a), true)
            <= max_dist
    }

    pub(super) fn step_fire(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }

        // 1. Tick existing burning arrows down and extinguish when depleted or stashed.
        let mut extinguished = Vec::new();
        for af in &mut self.fire.arrows {
            if af.flame_left <= 0.0 {
                continue;
            }
            if af.arrow >= self.props.len() || self.props[af.arrow].stashed {
                af.flame_left = 0.0;
                af.heat_time = 0.0;
                extinguished.push(af.arrow);
                continue;
            }
            af.flame_left -= dt;
            if af.flame_left <= 0.0 {
                af.flame_left = 0.0;
                af.heat_time = 0.0;
                extinguished.push(af.arrow);
            }
        }
        for arrow in extinguished {
            self.events.push(Event::ArrowExtinguish { arrow });
        }

        // 2. Heat held or nocked arrows whose tips are inside a fire source or burning prop.
        let prop_len = self.props.len();
        for a in 0..prop_len {
            if !self.is_arrow(a) || self.is_arrow_burning(a) {
                continue;
            }
            let p = &self.props[a];
            let held_or_nocked = !p.stashed
                && (p.held_by.is_some() || matches!(p.arrow, Some(archery::Arrow::Nocked { .. })));
            if !held_or_nocked {
                if let Some(af) = self.fire.arrows.iter_mut().find(|af| af.arrow == a) {
                    af.heat_time = 0.0;
                }
                continue;
            }
            let tip = self.prop_pose(a).apply(Vec3::NEG_Z * model::ARROW_HALF);
            if self.point_in_heat_for_arrow(tip) {
                let slot = self.ensure_arrow_fire_slot(a);
                let af = &mut self.fire.arrows[slot];
                af.heat_time += dt;
                if af.heat_time >= ARROW_IGNITE_TIME {
                    af.heat_time = 0.0;
                    af.flame_left = ARROW_FLAME_DURATION;
                    self.events.push(Event::ArrowIgnite { arrow: a });
                }
            } else if let Some(af) = self.fire.arrows.iter_mut().find(|af| af.arrow == a) {
                af.heat_time = 0.0;
            }
        }

        // 3. Advance burning flammables, spread fire, and collapse burnt-out destructibles.
        let mut spreaders = Vec::new();
        let mut collapses = Vec::new();
        for (idx, f) in self.fire.flammables.iter_mut().enumerate() {
            if !f.burning || f.collapsed {
                continue;
            }
            f.burn_time += dt;
            f.spread_timer += dt;
            if f.spread_timer >= FIRE_SPREAD_TIME {
                spreaders.push(f.prop);
            }
            if f.beacon.is_none() && f.burn_time >= f.collapse_time {
                f.collapsed = true;
                f.burning = false;
                collapses.push((idx, f.prop));
            }
        }

        let mut to_ignite = Vec::new();
        for src_prop in spreaders {
            for (idx, f) in self.fire.flammables.iter().enumerate() {
                if f.burning || f.collapsed || f.prop == src_prop || self.props[f.prop].stashed {
                    continue;
                }
                if self.flammables_within(src_prop, f.prop, FIRE_SPREAD_RADIUS)
                    && !to_ignite.contains(&idx)
                {
                    to_ignite.push(idx);
                }
            }
        }
        for idx in to_ignite {
            self.ignite_flammable(idx);
        }

        for (_idx, prop) in collapses {
            self.hide(prop);
            self.events.push(Event::BurnCollapse { prop });
        }
    }

    pub(super) fn extinguish_arrow(&mut self, arrow: usize) {
        self.fire.arrows.retain(|af| af.arrow != arrow);
    }

    pub(super) fn on_arrow_hit_fire(&mut self, arrow: usize, at: Vec3) {
        if !self.is_arrow_burning(arrow) {
            return;
        }
        let mut to_ignite = Vec::new();
        for (idx, f) in self.fire.flammables.iter().enumerate() {
            if f.burning || f.collapsed || self.props[f.prop].stashed {
                continue;
            }
            let center_dist = (self.prop_pose(f.prop).position - at).length();
            let c = &self.world.colliders[self.props[f.prop].collider];
            let collider_dist = c.shape().distance_to_point(c.position(), rv(at), true);
            if center_dist <= ARROW_HIT_IGNITE_RADIUS || collider_dist <= ARROW_HIT_IGNITE_RADIUS {
                to_ignite.push(idx);
            }
        }
        for idx in to_ignite {
            self.ignite_flammable(idx);
        }
    }

    pub(super) fn reset_fire(&mut self, station: usize) {
        for af in &mut self.fire.arrows {
            if af.arrow < self.props.len() && self.props[af.arrow].spawn.station == station {
                af.heat_time = 0.0;
                af.flame_left = 0.0;
            }
        }
        let mut to_deactivate = Vec::new();
        for f in &mut self.fire.flammables {
            if f.prop < self.props.len() && self.props[f.prop].spawn.station == station {
                f.burning = false;
                f.collapsed = false;
                f.burn_time = 0.0;
                f.spread_timer = 0.0;
                if let Some(src) = f.beacon_source {
                    to_deactivate.push(src);
                }
            }
        }
        for src in to_deactivate {
            self.set_fire_source_active(src, false);
        }
    }

    pub fn flame_views(&self) -> Vec<FlameView> {
        let mut views = Vec::new();
        for src in &self.fire.sources {
            if src.active {
                views.push(FlameView {
                    pos: src.pos,
                    radius: src.radius,
                    scale: 1.0,
                });
            }
        }
        for af in &self.fire.arrows {
            if af.flame_left > 0.0 && af.arrow < self.props.len() && !self.props[af.arrow].stashed {
                let tip = self
                    .prop_pose(af.arrow)
                    .apply(Vec3::NEG_Z * model::ARROW_HALF);
                views.push(FlameView {
                    pos: tip,
                    radius: 0.06,
                    scale: (af.flame_left / 2.0).clamp(0.25, 1.0),
                });
            }
        }
        for f in &self.fire.flammables {
            if !f.burning
                || f.collapsed
                || f.beacon_source.is_some()
                || f.prop >= self.props.len()
                || self.props[f.prop].stashed
            {
                continue;
            }
            let pos = self.prop_pose(f.prop).position + Vec3::Y * 0.12;
            let radius = self.props[f.prop].spawn.kind.radius().clamp(0.18, 0.45);
            let scale = if f.beacon.is_none() && f.collapse_time > 0.0 {
                1.0 - 0.35 * (f.burn_time / f.collapse_time).clamp(0.0, 1.0)
            } else {
                1.0
            };
            views.push(FlameView { pos, radius, scale });
        }
        views
    }

    pub(super) fn prop_burning(&self, i: usize) -> (bool, f32) {
        if let Some(f) = self.fire.flammables.iter().find(|f| f.prop == i) {
            let progress = if f.beacon.is_some() {
                0.0
            } else if f.collapsed {
                1.0
            } else if f.collapse_time > 0.0 {
                (f.burn_time / f.collapse_time).clamp(0.0, 1.0)
            } else if f.burning {
                1.0
            } else {
                0.0
            };
            return (f.burning, progress);
        }
        (self.is_arrow_burning(i), 0.0)
    }
}
