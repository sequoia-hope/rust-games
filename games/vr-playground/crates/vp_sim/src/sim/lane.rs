//! Station 9, the target lane: steel plates knocked flat by hits, a count
//! of hits on each, and the plates back up once all are down.

use super::*;

/// How long the plates stay down, all of them, before they come back up, s.
const PLATES_BACK: f32 = 2.0;
/// The widest a shot can miss a plate by and still count as aimed at it,
/// radians.
const AIMED: f32 = 0.2;

/// The lane's tally: shots aimed at each plate (the nearest to the
/// barrel's line), and hits.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LaneStats {
    pub shots: [u32; room::PLATES.len()],
    pub hits: [u32; room::PLATES.len()],
}

impl LaneStats {
    pub fn line(&self) -> String {
        let shot: u32 = self.shots.iter().sum();
        let hit: u32 = self.hits.iter().sum();
        let each: Vec<String> = room::PLATES
            .iter()
            .enumerate()
            .map(|(k, p)| {
                let d = Vec3::new(p.x - room::LANE_SPOT.x, 0.0, p.z - room::LANE_SPOT.z).length();
                format!("{d:.1} m: {}/{}", self.hits[k], self.shots[k])
            })
            .collect();
        format!("lane: {hit} of {shot} hit ({})", each.join(", "))
    }
}

impl Sim {
    /// The plates, in the order of `room::PLATES`.
    fn plate_props(&self) -> Vec<usize> {
        (0..self.props.len())
            .filter(|&i| self.props[i].spawn.kind == PropKind::Model(Model::Plate))
            .collect()
    }

    /// A shot from `from` along `dir` that struck `struck`: knocks a plate
    /// down, and tallies the lane.
    pub(super) fn on_shot(&mut self, from: Vec3, dir: Vec3, struck: Option<usize>) {
        let plates = self.plate_props();
        let aimed = plates
            .iter()
            .enumerate()
            .map(|(k, &p)| (k, dir.angle_between(self.prop_pose(p).position - from)))
            .filter(|&(_, a)| a < AIMED)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((k, _)) = aimed {
            self.lane.shots[k] += 1;
        }
        let Some(k) = struck.and_then(|s| plates.iter().position(|&p| p == s)) else {
            return;
        };
        self.lane.hits[k] += 1;
        let p = plates[k];
        let Some(f) = &self.props[p].fixture else {
            return;
        };
        if f.x > 0.3 {
            return;
        }
        let (axis, anchor) = (f.axis, f.anchor);
        let b = &mut self.world.bodies[self.props[p].body];
        let w = axis * model::PLATE_KNOCK;
        let com = gv(b.center_of_mass());
        b.set_angvel(rv(w), true);
        b.set_linvel(rv(w.cross(com - anchor)), true);
    }

    /// Once every plate has been down a while, they all come back up.
    pub(super) fn plates(&mut self, dt: f32) {
        let plates = self.plate_props();
        let all_down = !plates.is_empty()
            && plates
                .iter()
                .all(|&p| self.props[p].fixture.as_ref().is_some_and(|f| f.x > 1.4));
        self.plates_down = if all_down { self.plates_down + dt } else { 0.0 };
        if self.plates_down < PLATES_BACK {
            return;
        }
        self.plates_down = 0.0;
        for p in plates {
            let Some(f) = &mut self.props[p].fixture else {
                continue;
            };
            f.x = 0.0;
            f.settled = None;
            let up = f.pose_at(0.0);
            let b = &mut self.world.bodies[self.props[p].body];
            b.set_position(to_r(up), true);
            b.set_linvel(Vector::ZERO, true);
            b.set_angvel(Vector::ZERO, true);
        }
        self.events.push(Event::PlatesUp);
    }
}
