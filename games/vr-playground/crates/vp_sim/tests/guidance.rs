//! Starting, following and leaving a minigame without remembering a button:
//! the game starts when you pick up its weapon, its character says the next
//! step again when you touch them, and a door behind the start leads back.

mod common;

use common::{Hands, find_at};
use vp_sim::area::{
    BOW_START_SPOT, BOW_STATION, EXIT_PORTALS, GUN_START_SPOT, GUN_STATION, MAREN_POS,
    PORTAL_STATION, PORTALS, portal_at,
};
use vp_sim::minigame::{CharacterId, MinigameId, MinigameState};
use vp_sim::model::Model;
use vp_sim::script::hand;
use vp_sim::{Event, LEFT, Pose, RIGHT, Sim, Tuning, Vec3};

#[test]
fn picking_up_the_bow_starts_beacon_ridge() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::at(BOW_STATION);
    hands.run(&mut s, 0.2);
    assert_eq!(s.minigame_view(MinigameId::Bow).state, MinigameState::Intro);
    assert_eq!(s.guide(MinigameId::Bow).step, "Pick up the bow");

    let bow = find_at(&s, BOW_STATION, Model::Bow);
    hands.take(&mut s, LEFT, bow);
    assert_eq!(
        s.minigame_view(MinigameId::Bow).state,
        MinigameState::Playing
    );
    assert_eq!(
        hands.count(|e| matches!(
            e,
            Event::MinigameStart {
                id: MinigameId::Bow
            }
        )),
        1
    );
    assert_eq!(s.guide(MinigameId::Bow).step, "Light the watchtower beacon");
    // Holding it on does not start it again.
    hands.run(&mut s, 0.5);
    assert_eq!(hands.count(|e| matches!(e, Event::MinigameStart { .. })), 1);
}

#[test]
fn picking_up_the_pistol_starts_relay_depot() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::at(GUN_STATION);
    hands.run(&mut s, 0.2);
    assert_eq!(s.minigame_view(MinigameId::Gun).state, MinigameState::Intro);
    let gun = find_at(&s, GUN_STATION, Model::Pistol);
    hands.take(&mut s, RIGHT, gun);
    assert_eq!(
        s.minigame_view(MinigameId::Gun).state,
        MinigameState::Playing
    );
    assert_eq!(s.guide(MinigameId::Gun).step, "Shoot the cabinet padlocks");
}

#[test]
fn touching_maren_repeats_the_next_step() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::at(BOW_STATION);
    let bow = find_at(&s, BOW_STATION, Model::Bow);
    hands.take(&mut s, LEFT, bow);
    // Let her finish talking.
    for _ in 0..80 {
        if s.dialogue_line().is_none() {
            break;
        }
        hands.run(&mut s, 0.5);
    }
    assert!(s.dialogue_line().is_none(), "Maren is quiet");

    // The empty hand onto her shoulder.
    let r = hand(BOW_STATION, Vec3::ZERO, 0.0, 0.0).rotation;
    let on = MAREN_POS + Vec3::new(0.15, 1.3, 0.1);
    hands.glide(
        &mut s,
        RIGHT,
        Pose::new(on - r * vp_sim::GRAB_POINT, r),
        1.0,
    );
    let line = s.dialogue_line().expect("Maren speaks again");
    assert_eq!(line.speaker, CharacterId::Maren);
    assert_eq!(line.text, s.guide(MinigameId::Bow).how);
    assert!(line.text.contains("brazier"), "{}", line.text);

    // Once per touch: staying there does not restart the line.
    hands.run(&mut s, 2.0);
    let line = s.dialogue_line().expect("still the same line");
    assert_eq!(line.text, s.guide(MinigameId::Bow).how);
}

#[test]
fn the_door_behind_each_start_leads_back_to_the_hub() {
    for (start, exit) in [BOW_START_SPOT, GUN_START_SPOT]
        .into_iter()
        .zip(EXIT_PORTALS)
    {
        // Standing at the start (and stepping back a little) stays in the game.
        for back in [0.0, 0.5, 1.2] {
            let head = start + Vec3::new(0.0, 1.6, back);
            assert_eq!(portal_at(head), None, "{back} m back from {start}");
        }
        // Walking into the door leaves.
        let p = portal_at(exit.arch + Vec3::new(0.1, 1.6, 0.0)).expect("the door");
        assert_eq!(p.target_station, PORTAL_STATION);
        assert!(exit.arch.z > start.z, "behind the start, which faces -Z");
    }
    // The hub's portals still go to the games; the exit doors are not there.
    for p in PORTALS {
        let to = portal_at(p.arch + Vec3::Y * 1.6).expect("hub portal");
        assert_ne!(to.target_station, PORTAL_STATION);
    }
}

#[test]
fn the_guide_follows_the_objectives_and_the_win() {
    let s = Sim::new(Tuning::default());
    for id in [MinigameId::Bow, MinigameId::Gun] {
        let g = s.guide(id);
        assert!(g.how.contains("glowing door"), "{id:?}: {}", g.how);
    }
}

#[test]
fn a_marker_shows_where_the_next_bow_step_is() {
    use vp_sim::bow_area::BEACON_POSITIONS;
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::at(BOW_STATION);
    hands.run(&mut s, 0.2);
    let bow = find_at(&s, BOW_STATION, Model::Bow);
    // First the bow on the bench.
    let m = s.objective_marker().expect("a marker before the game");
    assert!((m - s.prop_pose(bow).position).length() < 0.3, "{m:?}");
    // Then the watchtower beacon.
    hands.take(&mut s, LEFT, bow);
    let m = s.objective_marker().expect("a marker in play");
    let flat = |v: Vec3| Vec3::new(v.x, 0.0, v.z);
    assert!(
        (flat(m) - flat(BEACON_POSITIONS[0])).length() < 0.1,
        "{m:?}"
    );
    // None in the hub.
    let hub = Sim::new(Tuning::default());
    assert_eq!(hub.objective_marker(), None);
}

#[test]
fn maren_is_not_in_line_with_the_first_beacon() {
    use vp_sim::bow_area::BEACON_POSITIONS;
    let flat =
        |v: Vec3| Vec3::new(v.x, 0.0, v.z) - Vec3::new(BOW_START_SPOT.x, 0.0, BOW_START_SPOT.z);
    let to_maren = flat(MAREN_POS).normalize();
    let to_beacon = flat(BEACON_POSITIONS[0]).normalize();
    let apart = to_maren.angle_between(to_beacon).to_degrees();
    assert!(apart > 30.0, "Maren is {apart:.0}° from the beacon's line");
}

#[test]
fn squeezing_the_bow_hand_away_from_a_line_still_drops_it() {
    // Only closing on a rigged line puts the bow on the back.
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::at(BOW_STATION);
    let bow = find_at(&s, BOW_STATION, Model::Bow);
    hands.take(&mut s, LEFT, bow);
    hands.grip[LEFT] = 0.0;
    hands.run(&mut s, 0.1);
    assert_eq!(s.holding(LEFT), Some(bow), "sticky");
    assert_eq!(s.slung_bow(), None);
    // Squeezing (and holding the squeeze) away from any line still lets it go.
    hands.grip[LEFT] = 1.0;
    hands.run(&mut s, 0.6);
    assert_eq!(s.holding(LEFT), None);
    assert_eq!(s.slung_bow(), None);
}
