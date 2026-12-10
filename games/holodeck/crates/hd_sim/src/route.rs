//! The way to where the player is due: what the watch's arrow points at.
//!
//! A handful of points about the pavilion, joined wherever one can be
//! walked to from another in a straight line (`level::line_of_walk`), each
//! knowing how far it is from the goal by the shortest way. The arrow
//! points at whichever point the player can walk straight to that leaves
//! the least way to go, so it never points through a wall, moves on as
//! they do, and is right from anywhere they can get to.

use glam::{Vec2, Vec3};

use crate::level;

/// How clear of a wall the way between two points is kept, m, and how
/// clear the player's own first step need be.
const LANE: f32 = 0.25;
const STEP: f32 = 0.2;

/// Where the arrow points now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Waypoint {
    /// The point to head for, on the floor.
    pub at: Vec3,
    /// What the player is due at, as the watch names it ("DECK 7").
    pub name: &'static str,
    /// This is the place itself, not a point on the way.
    pub last: bool,
    /// How far there is still to go by this way, m.
    pub left: f32,
}

/// The points and the way from each to the goal.
#[derive(Clone, Debug)]
pub struct Net {
    walls: Vec<(Vec2, Vec2)>,
    nodes: Vec<Vec2>,
    /// From each node to the goal by the shortest way, m.
    cost: Vec<f32>,
    name: &'static str,
}

/// Inside Deck 7, clear of its arch: where the way there ends.
pub const DECK7_INSIDE: Vec2 = Vec2::new(2.3, 1.0);

/// The points of the way to Deck 7, the goal first: the deck, the arch,
/// the concourse, the atrium about its desk, the doors, the path, the
/// pad about the shuttle and its cabin, and the lawns all round.
const TO_DECK7: &[[f32; 2]] = &[
    [DECK7_INSIDE.x, DECK7_INSIDE.y],
    [4.6, 1.0],
    [4.8, -3.6],
    [4.8, -6.8],
    [6.8, -3.8],
    [7.9, -6.8],
    [6.0, -13.0],
    [2.0, -13.2],
    [4.0, -10.2],
    [4.0, -20.0],
    [4.0, -23.2],
    [4.0, -29.6],
    [4.0, -33.6],
    [0.3, -29.6],
    [7.7, -29.6],
    [0.3, -38.3],
    [7.7, -38.3],
    [-1.5, -18.5],
    [-1.5, -8.0],
    [10.3, -8.0],
    [10.3, -18.5],
    [7.0, 5.0],
    [13.0, 0.0],
    [16.5, 3.0],
    [13.0, 8.5],
    [8.0, 14.5],
    [17.2, 8.4],
    [17.2, 12.5],
    [0.0, 7.7],
    [-7.7, 7.7],
    [-7.7, -2.0],
    [-7.7, -5.05],
    [-13.0, -2.0],
    [-13.0, -24.0],
    [-5.0, -25.0],
    [13.5, -25.0],
    [17.5, -25.0],
    [17.5, -7.0],
    [14.5, -13.0],
    [14.8, -9.0],
    [14.8, -16.9],
    [13.0, -15.0],
    [11.0, -15.0],
    [14.0, -4.0],
    [-1.0, -1.0],
    [0.0, 2.2],
];

/// Inside the cafeteria, before the counter: where the way to lunch
/// ends; and its doorway, either side.
pub const CAFE_INSIDE: Vec2 = Vec2::new(14.7, -17.6);
const TO_CAFE: &[[f32; 2]] = &[
    [CAFE_INSIDE.x, CAFE_INSIDE.y],
    [13.0, -15.0],
    [11.2, -15.0],
    [9.0, -15.0],
];

impl Net {
    /// The way to the cafeteria from anywhere: in by its doorway off the
    /// atrium, and otherwise as the way to Deck 7 goes (out of the room
    /// by its arch, along the concourse).
    pub fn to_cafe() -> Net {
        let mut nodes: Vec<Vec2> = TO_CAFE.iter().map(|&[x, z]| Vec2::new(x, z)).collect();
        nodes.extend(TO_DECK7.iter().map(|&[x, z]| Vec2::new(x, z)));
        nodes.push(Vec2::new(
            crate::level::ROOM_MIDDLE.x,
            crate::level::ROOM_MIDDLE.z,
        ));
        Net::new(nodes, "CAFETERIA")
    }

    /// The way to Deck 7 from anywhere.
    pub fn to_deck7() -> Net {
        let nodes: Vec<Vec2> = TO_DECK7.iter().map(|&[x, z]| Vec2::new(x, z)).collect();
        Net::new(nodes, "DECK 7")
    }

    /// A net over `nodes`, the first of them the goal.
    fn new(nodes: Vec<Vec2>, name: &'static str) -> Net {
        let walls = level::walls();
        let n = nodes.len();
        // The shortest way from every node to the first, over the pairs
        // that can be walked between.
        let mut cost = vec![f32::INFINITY; n];
        let mut done = vec![false; n];
        cost[0] = 0.0;
        for _ in 0..n {
            let Some(k) = (0..n)
                .filter(|&k| !done[k] && cost[k].is_finite())
                .min_by(|&a, &b| cost[a].total_cmp(&cost[b]))
            else {
                break;
            };
            done[k] = true;
            for j in 0..n {
                if done[j] || !level::line_of_walk(&walls, nodes[k], nodes[j], LANE) {
                    continue;
                }
                let through = cost[k] + (nodes[k] - nodes[j]).length();
                if through < cost[j] {
                    cost[j] = through;
                }
            }
        }
        Net {
            walls,
            nodes,
            cost,
            name,
        }
    }

    pub fn nodes(&self) -> &[Vec2] {
        &self.nodes
    }

    /// How far node `k` is from the goal by the shortest way, m.
    pub fn cost(&self, k: usize) -> f32 {
        self.cost[k]
    }

    /// Whether someone at `a` can walk straight to `b`.
    pub fn clear(&self, a: Vec2, b: Vec2) -> bool {
        level::line_of_walk(&self.walls, a, b, STEP)
    }

    /// Where the arrow points for someone standing at `from`: the point
    /// they can walk straight to that leaves the least way to go; if they
    /// can see none (they should not be where they are), the nearest.
    pub fn toward(&self, from: Vec3) -> Waypoint {
        let p = Vec2::new(from.x, from.z);
        let best = |seen: bool| {
            (0..self.nodes.len())
                .filter(|&k| self.cost[k].is_finite())
                .filter(|&k| !seen || self.clear(p, self.nodes[k]))
                .map(|k| {
                    let d = (self.nodes[k] - p).length();
                    // Unseen, the nearest; seen, the least way to go,
                    // and of two points on the same line the further
                    // (someone standing on a point is shown the next).
                    (k, if seen { d + self.cost[k] - 1e-3 * d } else { d })
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(k, _)| k)
        };
        let k = best(true).or_else(|| best(false)).unwrap_or(0);
        let at = self.nodes[k];
        Waypoint {
            at: Vec3::new(at.x, level::floor_y(at.x, at.y), at.y),
            name: self.name,
            last: k == 0,
            left: (at - p).length() + self.cost[k],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_point_has_a_way_to_the_deck() {
        let net = Net::to_deck7();
        for (k, n) in net.nodes().iter().enumerate() {
            assert!(net.cost(k).is_finite(), "no way from {n} to Deck 7");
        }
        // From the cabin it is all of the path, the atrium and the
        // concourse: getting on for forty metres.
        let cabin = net.toward(level::CABIN_START);
        assert!(cabin.left > 34.0 && cabin.left < 42.0, "{}", cabin.left);
    }
}
