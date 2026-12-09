//! Signing in: whether the ink on the sheet is an X.
//!
//! An X is two lines that cross: two strokes (or one stroke that comes
//! back across itself), each at least [`ARM`] long, crossing at more than
//! [`ANGLE`] with a little of each on both sides of the crossing. The
//! clerk is easier still about what is accepted (`Game`'s sign-in beat):
//! this only says what an X is.

use glam::Vec2;
use vp_sim::Stroke;

/// The least a line of an X is long, m.
pub const ARM: f32 = 0.04;
/// The least angle two lines of an X cross at, degrees.
pub const ANGLE: f32 = 30.0;
/// How much of each line there must be on either side of the crossing, m:
/// two lines that only touch at their ends are a V.
pub const PAST: f32 = 0.01;
/// The spacing the ink is thinned to before it is looked at, m.
const THIN: f32 = 0.004;
/// How far either side of a crossing a line's direction is taken over, m.
const REACH: f32 = 0.02;

/// A stroke thinned to points at least `THIN` apart, each with how far
/// along the line it is.
struct Path {
    points: Vec<(Vec2, f32)>,
    length: f32,
}

impl Path {
    fn of(stroke: &Stroke) -> Path {
        let mut points: Vec<(Vec2, f32)> = Vec::new();
        let mut length = 0.0;
        let mut last: Option<Vec2> = None;
        for (k, &p) in stroke.points.iter().enumerate() {
            if let Some(l) = last {
                length += (p - l).length();
            }
            last = Some(p);
            let far = points.last().is_none_or(|&(q, _)| (p - q).length() >= THIN);
            if far || k + 1 == stroke.points.len() {
                points.push((p, length));
            }
        }
        Path { points, length }
    }

    /// The point `s` along the line.
    fn at(&self, s: f32) -> Vec2 {
        let s = s.clamp(0.0, self.length);
        let k = self
            .points
            .partition_point(|&(_, d)| d < s)
            .clamp(1, self.points.len() - 1);
        let ((a, da), (b, db)) = (self.points[k - 1], self.points[k]);
        if db - da < 1e-9 {
            return b;
        }
        a.lerp(b, (s - da) / (db - da))
    }

    /// Which way the line runs about `s`.
    fn heading(&self, s: f32) -> Vec2 {
        (self.at(s + REACH) - self.at(s - REACH)).normalize_or_zero()
    }
}

/// Where segments `a` and `b` cross, as how far along each (0 to 1).
fn crossing(a: (Vec2, Vec2), b: (Vec2, Vec2)) -> Option<(f32, f32)> {
    let (r, s) = (a.1 - a.0, b.1 - b.0);
    let den = r.perp_dot(s);
    if den.abs() < 1e-12 {
        return None;
    }
    let t = (b.0 - a.0).perp_dot(s) / den;
    let u = (b.0 - a.0).perp_dot(r) / den;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some((t, u))
}

/// Whether lines `a` and `b` (the same line, if `same`) cross as the arms
/// of an X do.
fn cross(a: &Path, b: &Path, same: bool) -> bool {
    if a.length < ARM || b.length < ARM || a.points.len() < 2 || b.points.len() < 2 {
        return false;
    }
    let least = ANGLE.to_radians().sin();
    for i in 1..a.points.len() {
        let (a0, a1) = (a.points[i - 1], a.points[i]);
        let from = if same { i + 2 } else { 1 };
        for j in from..b.points.len() {
            let (b0, b1) = (b.points[j - 1], b.points[j]);
            let Some((t, u)) = crossing((a0.0, a1.0), (b0.0, b1.0)) else {
                continue;
            };
            let sa = a0.1 + t * (a1.1 - a0.1);
            let sb = b0.1 + u * (b1.1 - b0.1);
            let room = |p: &Path, s: f32| s >= PAST && p.length - s >= PAST;
            if !room(a, sa) || !room(b, sb) {
                continue;
            }
            // One line back across itself: an arm's length of it between
            // the two passes.
            if same && (sb - sa).abs() < ARM {
                continue;
            }
            if a.heading(sa).perp_dot(b.heading(sb)).abs() > least {
                return true;
            }
        }
    }
    false
}

/// Whether the ink has an X in it.
pub fn is_x(strokes: &[Stroke]) -> bool {
    let paths: Vec<Path> = strokes.iter().map(Path::of).collect();
    for (i, a) in paths.iter().enumerate() {
        if a.length >= 2.0 * ARM && cross(a, a, true) {
            return true;
        }
        for b in &paths[i + 1..] {
            if cross(a, b, false) {
                return true;
            }
        }
    }
    false
}

/// How much ink there is, m.
pub fn ink(strokes: &[Stroke]) -> f32 {
    strokes
        .iter()
        .map(|s| {
            s.points
                .windows(2)
                .map(|w| (w[1] - w[0]).length())
                .sum::<f32>()
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(from: Vec2, to: Vec2) -> Stroke {
        let n = 60;
        Stroke {
            color: [0; 3],
            points: (0..=n)
                .map(|k| from.lerp(to, k as f32 / n as f32))
                .collect(),
            length: (to - from).length(),
            top_speed: 0.0,
        }
    }

    fn v(x: f32, y: f32) -> Vec2 {
        Vec2::new(x, y)
    }

    #[test]
    fn two_lines_that_cross_are_an_x() {
        let x = [
            line(v(-0.08, -0.07), v(0.08, 0.07)),
            line(v(-0.08, 0.07), v(0.08, -0.07)),
        ];
        assert!(is_x(&x));
        assert!((ink(&x) - 2.0 * v(0.16, 0.14).length()).abs() < 1e-3);
        // Small, lopsided, drawn the other way: still an X.
        assert!(is_x(&[
            line(v(0.02, 0.0), v(-0.03, 0.01)),
            line(v(0.0, -0.035), v(-0.01, 0.02)),
        ]));
    }

    #[test]
    fn lines_that_do_not_cross_are_not() {
        // One line; two side by side; a V that meets at its point; a T.
        assert!(!is_x(&[line(v(-0.1, 0.0), v(0.1, 0.0))]));
        assert!(!is_x(&[
            line(v(-0.1, 0.0), v(0.1, 0.0)),
            line(v(-0.1, 0.03), v(0.1, 0.03)),
        ]));
        assert!(!is_x(&[
            line(v(-0.05, 0.08), v(0.0, 0.0)),
            line(v(0.05, 0.08), v(0.0, 0.0)),
        ]));
        assert!(!is_x(&[
            line(v(-0.05, 0.05), v(0.05, 0.05)),
            line(v(0.0, 0.05), v(0.0, -0.05)),
        ]));
        assert!(!is_x(&[]));
    }

    #[test]
    fn a_crossing_too_slight_or_too_short_is_not() {
        // Twenty degrees apart.
        let a = 10f32.to_radians();
        assert!(!is_x(&[
            line(v(-0.1, -0.1 * a.tan()), v(0.1, 0.1 * a.tan())),
            line(v(-0.1, 0.1 * a.tan()), v(0.1, -0.1 * a.tan())),
        ]));
        // A dot across a line.
        assert!(!is_x(&[
            line(v(-0.1, 0.0), v(0.1, 0.0)),
            line(v(0.0, -0.012), v(0.0, 0.012)),
        ]));
    }

    #[test]
    fn one_line_back_across_itself_is_an_x() {
        // Down one arm, round, and back across it, the pen never lifted.
        let mut points = Vec::new();
        for (from, to) in [
            (v(-0.08, 0.07), v(0.08, -0.07)),
            (v(0.08, -0.07), v(0.08, 0.07)),
            (v(0.08, 0.07), v(-0.08, -0.07)),
        ] {
            points.extend(line(from, to).points);
        }
        let one = Stroke {
            color: [0; 3],
            points,
            length: 0.0,
            top_speed: 0.0,
        };
        assert!(is_x(&[one]));
        // A ring that closes on itself is not.
        let ring = Stroke {
            color: [0; 3],
            points: (0..=130)
                .map(|k| {
                    let a = k as f32 * 0.05;
                    v(0.06 * a.cos(), 0.06 * a.sin())
                })
                .collect(),
            length: 0.0,
            top_speed: 0.0,
        };
        assert!(!is_x(&[ring]));
    }
}
