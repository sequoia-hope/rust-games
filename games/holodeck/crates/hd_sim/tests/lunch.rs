//! Lunch, with hands alone: a tray off the stack, a handful scooped out of
//! each pan and tipped onto it, carried to a table by the window, and
//! three mouthfuls, seated.

mod common;

use common::*;
use hd_sim::level::{self, Food};
use hd_sim::vp_sim::{LEFT, Pose, RIGHT, Vec3};
use hd_sim::{Beat, Game, GameEvent};

/// Where to stand at the counter: up against it.
const AT_COUNTER: f32 = level::COUNTER.z + level::COUNTER_HALF.z + 0.4;

/// Where the tray is held: in front, over the rail, a little up.
fn tray_held(h: &Hands) -> Vec3 {
    h.point(-0.12, 1.02, 0.32)
}

/// Takes a tray in the left hand and holds it out, level.
fn take_tray(h: &mut Hands, g: &mut Game) {
    let tray = g.props.tray;
    let spot = Vec3::new(level::TRAY_SPOT.x + 0.2, 0.0, AT_COUNTER);
    h.go(g, spot, 0.6);
    h.stand(g, spot, 0.0);
    h.take(g, LEFT, tray);
    let to = h.grabbing(tray_held(h) + Vec3::Y * 0.03);
    h.glide(g, LEFT, to, 0.4);
    h.run(g, 0.3);
}

/// Steps along the counter to food `f`'s pan, the tray coming too.
fn to_pan(h: &mut Hands, g: &mut Game, f: Food) {
    let pan = level::pan_spot(f);
    h.stand(g, Vec3::new(pan.x + 0.12, 0.0, AT_COUNTER), 0.0);
    h.run(g, 0.3);
}

/// Hand `hand` closes over the food at `at`, coming down on it from
/// above: how many bits it comes up with.
fn scoop(h: &mut Hands, g: &mut Game, hand: usize, at: Vec3) -> usize {
    h.grip[hand] = 0.0;
    let above = h.grabbing(at + Vec3::Y * 0.2);
    h.glide(g, hand, above, 0.3);
    let on = h.grabbing(at + Vec3::Y * 0.015);
    h.glide(g, hand, on, 0.3);
    h.run(g, 0.1);
    h.grip[hand] = 1.0;
    h.run(g, 0.15);
    let up = h.grabbing(at + Vec3::Y * 0.25);
    h.glide(g, hand, up, 0.3);
    g.handful(hand).len()
}

/// A handful of `f` from its pan, tipped out over the tray.
fn serve(h: &mut Hands, g: &mut Game, f: Food) {
    to_pan(h, g, f);
    let n = scoop(h, g, RIGHT, level::pan_spot(f));
    assert!(n >= 3, "a handful of {}: {n}", f.name());
    // Over the tray's far corner, clear of the hand on its middle.
    let tray = g.sim.prop_pose(g.props.tray);
    let over = tray.apply(Vec3::new(0.1, 0.08, -0.06));
    let to = h.grabbing(over);
    h.glide(g, RIGHT, to, 0.4);
    h.run(g, 0.1);
    h.grip[RIGHT] = 0.0;
    h.run(g, 0.6);
    assert!(g.handful(RIGHT).is_empty(), "let go of");
    // Straight up off it, then back.
    let up = Pose::new(
        h.pose[RIGHT].position + Vec3::Y * 0.25,
        h.pose[RIGHT].rotation,
    );
    h.glide(g, RIGHT, up, 0.2);
    let rest = h.hand(0.3, 1.3, 0.2);
    h.glide(g, RIGHT, rest, 0.2);
}

/// How many of the bits of food are on the tray.
fn on_tray(g: &Game) -> usize {
    let tray = g.sim.prop_pose(g.props.tray);
    let h = level::TRAY_HALF;
    g.props
        .bits
        .iter()
        .flatten()
        .filter(|&&b| !g.sim.is_stashed(b))
        .filter(|&&b| {
            let l = tray.inverse().apply(g.sim.prop_pose(b).position);
            l.x.abs() < h.x + 0.01 && l.z.abs() < h.z + 0.01 && l.y > 0.0 && l.y < 0.12
        })
        .count()
}

/// A handful off the tray in the right hand, to the mouth.
fn bite(h: &mut Hands, g: &mut Game) {
    let tray = g.sim.prop_pose(g.props.tray);
    let bit = g
        .props
        .bits
        .iter()
        .flatten()
        .copied()
        .filter(|&b| !g.sim.is_stashed(b) && g.sim.tucked(b).is_none())
        .min_by(|&a, &b| {
            let d = |i: usize| (g.sim.prop_pose(i).position - tray.position).length();
            d(a).total_cmp(&d(b))
        })
        .expect("something to eat");
    let at = g.sim.prop_pose(bit).position;
    assert!(scoop(h, g, RIGHT, at) > 0, "a handful off the tray");
    let mouth = h.head().apply(Vec3::new(0.0, -0.08, -0.07));
    let to = h.grabbing(mouth);
    h.glide(g, RIGHT, to, 0.5);
    h.run(g, 0.3);
    h.grip[RIGHT] = 0.0;
    let rest = h.hand(0.25, 1.1, 0.25);
    h.glide(g, RIGHT, rest, 0.3);
    h.run(g, 0.2);
}

#[test]
fn lunch_is_served_carried_and_eaten_with_hands_alone() {
    let (mut g, mut h) = at(Beat::Lunch);
    // Into the cafeteria, by the watch.
    for _ in 0..10 {
        if g.beat() != Beat::Lunch {
            break;
        }
        let way = g.waypoint().expect("the watch points to lunch");
        assert_eq!(way.name, "CAFETERIA");
        h.teleport(&mut g, way.at)
            .unwrap_or_else(|| panic!("no landing toward {} from {}", way.at, h.feet));
        h.run(&mut g, 1.0);
    }
    assert_eq!(g.beat(), Beat::Serve);
    assert!(level::in_cafe(h.head().position));
    hear_out(&mut h, &mut g);
    assert!(h.said("cook.hail"));
    assert!(g.cook().hailing || h.said("cook.hail"));
    take_tray(&mut h, &mut g);
    assert!(h.said("cook.tray"));
    for (k, f) in Food::ALL.into_iter().enumerate() {
        serve(&mut h, &mut g, f);
        assert!(g.served()[f.index()], "the {} is on the tray", f.name());
        if k + 1 < Food::ALL.len() {
            assert_eq!(g.beat(), Beat::Serve);
        }
    }
    assert_eq!(g.beat(), Beat::Eat);
    assert!(h.said("cook.done"));
    let on = on_tray(&g);
    assert!(on >= 15, "most of it is on the tray: {on}");
    assert!(
        !h.said("cook.notray") && !h.said("cook.splat"),
        "{:?} on floor {}",
        lines_said(&h),
        g.day_report().map_or(0, |r| r.on_floor)
    );
    // To a table, the tray and its lunch carried.
    let seat = level::seat(0);
    h.go(&mut g, seat, 0.6);
    h.stand(&mut g, seat, level::SEAT_YAW);
    h.run(&mut g, 0.3);
    let carried = on_tray(&g);
    assert!(
        carried + 2 >= on,
        "hardly anything fell off on the way: {carried} of {on}"
    );
    let on = carried;
    // Down on the table.
    let table = level::TABLES[0];
    let tray_y = level::TABLE_TOP + level::TRAY_HALF.y + 0.004;
    let over = h.grabbing(Vec3::new(table.x, tray_y + 0.1, table.z) + Vec3::Y * 0.03);
    // Slowly, as anyone carries a full tray.
    h.glide(&mut g, LEFT, over, 1.5);
    let down = h.grabbing(Vec3::new(table.x, tray_y, table.z) + Vec3::Y * 0.03);
    h.glide(&mut g, LEFT, down, 0.4);
    h.grip[LEFT] = 0.0;
    h.run(&mut g, 0.5);
    let up = Pose::new(
        h.pose[LEFT].position + Vec3::Y * 0.25,
        h.pose[LEFT].rotation,
    );
    h.glide(&mut g, LEFT, up, 0.2);
    let rest = h.hand(-0.3, 1.2, 0.2);
    h.glide(&mut g, LEFT, rest, 0.2);
    h.run(&mut g, 0.5);
    let set = on_tray(&g);
    assert!(set + 1 >= on, "set down with its lunch: {set} of {on}");
    let tray = g.sim.prop_pose(g.props.tray).position;
    assert!(
        (tray.y - level::TABLE_TOP).abs() < 0.05,
        "on the table: {tray}"
    );
    hear_out(&mut h, &mut g);
    for n in 1..=3 {
        bite(&mut h, &mut g);
        assert_eq!(g.bites(), n);
    }
    assert!(h.saw(|e| matches!(e, GameEvent::Bite { .. })));
    assert!(h.said("eat.1") && h.said("eat.2") && h.said("done.1"));
    assert_eq!(g.beat(), Beat::DayDone);
    while g.day_report().is_none() {
        h.run(&mut g, 0.5);
        assert!(g.beat_time() < 30.0, "the day never ended");
    }
    let report = g.day_report().expect("done");
    assert_eq!(report.bites, 3);
    assert!(h.said("done.2"));
}

#[test]
fn a_handful_dropped_is_a_mess_and_the_cook_says_so_once() {
    let (mut g, mut h) = at(Beat::Serve);
    let f = Food::Chickpeas;
    to_pan(&mut h, &mut g, f);
    // No tray yet: she says take one first, once.
    for _ in 0..2 {
        assert!(scoop(&mut h, &mut g, RIGHT, level::pan_spot(f)) > 0);
        // Flung down at the floor.
        let to = Pose::new(h.point(0.5, 0.3, -0.3), h.hand(0.0, 0.0, 0.0).rotation);
        h.glide(&mut g, RIGHT, to, 0.15);
        h.grip[RIGHT] = 0.0;
        h.run(&mut g, 1.5);
        let rest = h.hand(0.25, 1.1, 0.2);
        h.glide(&mut g, RIGHT, rest, 0.2);
        assert!(h.saw(|e| matches!(e, GameEvent::Splat { .. })));
    }
    // Once (begun again if the mess cut it off).
    assert!((1..=2).contains(&times(&h, "cook.notray")));
    assert!(g.day_report().is_none());
    hear_out(&mut h, &mut g);
    assert!(h.said("cook.splat"), "{:?}", lines_said(&h));
    assert_eq!(times(&h, "cook.splat"), 1);
    assert!(!g.served()[f.index()]);
    // The pan is full again.
    h.run(&mut g, 3.0);
    let in_pan = g.props.bits[f.index()]
        .into_iter()
        .filter(|&b| !g.sim.is_stashed(b) && level::in_pan_of(f, g.sim.prop_pose(b).position))
        .count();
    assert!(in_pan >= level::PAN_FILL, "{in_pan} in the pan");
}

#[test]
fn a_palm_turned_up_scoops_and_carries_food_until_it_tips() {
    let (mut g, mut h) = at(Beat::Serve);
    let f = Food::Potatoes;
    to_pan(&mut h, &mut g, f);
    let pan = level::pan_spot(f);
    // The palm up (the hand's frame has it down), flat under the food.
    let palm_up = |h: &Hands, at: Vec3| {
        let r = h.grabbing(at).rotation * vp_sim_quat_z_pi();
        Pose::new(at - r * hd_sim::vp_sim::GRAB_POINT, r)
    };
    let low = palm_up(&h, pan + Vec3::new(0.0, 0.0, 0.0));
    h.glide(
        &mut g,
        RIGHT,
        palm_up(&h, pan + Vec3::new(0.0, 0.2, 0.0)),
        0.3,
    );
    h.glide(&mut g, RIGHT, low, 0.4);
    // Lifted, open: the food on it comes up.
    h.glide(&mut g, RIGHT, palm_up(&h, pan + Vec3::Y * 0.3), 0.4);
    let n = g.handful(RIGHT).len();
    assert!(n > 0, "a scoop");
    h.run(&mut g, 0.5);
    assert_eq!(g.handful(RIGHT).len(), n, "carried on an open palm");
    // Turned over: it falls.
    let over = h.grabbing(pan + Vec3::Y * 0.3);
    h.glide(&mut g, RIGHT, over, 0.3);
    assert!(g.handful(RIGHT).is_empty(), "tipped out");
}

/// Half a turn about the hand's own Z: palm down to palm up.
fn vp_sim_quat_z_pi() -> hd_sim::vp_sim::Quat {
    hd_sim::vp_sim::Quat::from_rotation_z(std::f32::consts::PI)
}

#[test]
fn eating_standing_up_at_the_counter_is_not_lunch() {
    let (mut g, mut h) = at(Beat::Serve);
    let f = Food::Tofu;
    to_pan(&mut h, &mut g, f);
    assert!(scoop(&mut h, &mut g, RIGHT, level::pan_spot(f)) > 0);
    let mouth = h.head().apply(Vec3::new(0.0, -0.08, -0.07));
    let to = h.grabbing(mouth);
    h.glide(&mut g, RIGHT, to, 0.5);
    h.run(&mut g, 0.3);
    assert_eq!(g.bites(), 0);
    assert!(h.said("cook.early") || g.saying().is_some_and(|s| s.line.id == "cook.early"));
    assert_eq!(g.beat(), Beat::Serve);
}
