//! The characters speak only lines from the script (`vp_sim::lines`), and
//! answer what the player does: a word on an arrow at the beacon, one on a
//! drone switched off, and a memory and the next step after a quiet while.

mod common;

use common::{Hands, find_at};
use vp_sim::area::{BOW_STATION, GUN_STATION};
use vp_sim::bow_area::BEACON_POSITIONS;
use vp_sim::lines;
use vp_sim::minigame::{MinigameId, MinigameState};
use vp_sim::model::Model;
use vp_sim::{HitKind, LEFT, Sim, Tuning, Vec3};

/// Runs `secs`, checking every line spoken is the script's, word for word;
/// returns the ids heard, in order, without repeats in a row.
fn listen(s: &mut Sim, hands: &mut Hands, secs: f32) -> Vec<&'static str> {
    let mut heard: Vec<&'static str> = Vec::new();
    for _ in 0..(secs / 0.1) as usize {
        hands.run(s, 0.1);
        if let Some(l) = s.dialogue_line() {
            let script = lines::get(l.id).unwrap_or_else(|| panic!("{} not in the script", l.id));
            assert_eq!(script.text, l.text, "{}", l.id);
            assert_eq!(script.who, l.speaker, "{}", l.id);
            if heard.last() != Some(&l.id) {
                heard.push(l.id);
            }
        }
    }
    heard
}

fn quiet(s: &mut Sim, hands: &mut Hands) {
    for _ in 0..80 {
        if s.dialogue_line().is_none() {
            return;
        }
        hands.run(s, 0.5);
    }
    panic!("never quiet");
}

#[test]
fn every_spoken_line_is_in_the_script() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::at(BOW_STATION);
    let heard = listen(&mut s, &mut hands, 3.0);
    assert_eq!(heard.first(), Some(&lines::MAREN_INTRO_1.id));
    let bow = find_at(&s, BOW_STATION, Model::Bow);
    hands.take(&mut s, LEFT, bow);
    let heard = listen(&mut s, &mut hands, 30.0);
    assert_eq!(
        &heard[..3],
        &[
            lines::MAREN_START_1.id,
            lines::MAREN_STEP_BEACON1.id,
            lines::MAREN_START_2.id
        ]
    );

    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::at(GUN_STATION);
    let heard = listen(&mut s, &mut hands, 25.0);
    assert_eq!(
        heard,
        [
            lines::TINKER_INTRO_1.id,
            lines::TINKER_INTRO_2.id,
            lines::TINKER_INTRO_3.id,
            lines::TINKER_INTRO_4.id
        ]
    );
}

#[test]
fn a_quiet_while_brings_a_memory_and_the_next_step() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::at(BOW_STATION);
    let bow = find_at(&s, BOW_STATION, Model::Bow);
    hands.take(&mut s, LEFT, bow);
    quiet(&mut s, &mut hands);
    let heard = listen(&mut s, &mut hands, 20.0);
    assert!(heard.is_empty(), "too soon: {heard:?}");
    let heard = listen(&mut s, &mut hands, 12.0);
    assert!(
        lines::MAREN_IDLE.iter().any(|l| l.id == heard[0]),
        "{heard:?}"
    );
    assert_eq!(heard[1], s.guide(MinigameId::Bow).line.id);
}

#[test]
fn maren_answers_an_unlit_arrow_on_the_beacon() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::at(BOW_STATION);
    let bow = find_at(&s, BOW_STATION, Model::Bow);
    hands.take(&mut s, LEFT, bow);
    quiet(&mut s, &mut hands);
    assert_eq!(
        s.minigame_view(MinigameId::Bow).state,
        MinigameState::Playing
    );
    let target = BEACON_POSITIONS[0] + Vec3::Y * 0.5;
    let from = target + Vec3::new(0.0, 0.6, 4.0);
    assert!(s.shoot(HitKind::Arrow, from, target - from));
    let heard = listen(&mut s, &mut hands, 2.0);
    assert!(
        heard.iter().any(|id| lines::MAREN_UNLIT
            .iter()
            .chain(lines::MAREN_CLOSE)
            .any(|l| l.id == *id)),
        "{heard:?}"
    );
}

#[test]
fn tinker7_answers_a_drone_switched_off() {
    let mut s = Sim::new(Tuning::default());
    let mut hands = Hands::at(GUN_STATION);
    let gun = find_at(&s, GUN_STATION, Model::Pistol);
    hands.take(&mut s, LEFT, gun);
    quiet(&mut s, &mut hands);
    // Shoot the first drone until it is down.
    let mut heard = Vec::new();
    for _ in 0..40 {
        let Some(d) = s
            .drone_views()
            .into_iter()
            .find(|d| !d.is_carrier && d.hp > 0)
        else {
            break;
        };
        // Each new wave is announced first; a reaction waits for quiet.
        quiet(&mut s, &mut hands);
        let from = s.head().position;
        s.shoot(HitKind::Bullet, from, d.pose.position - from);
        heard.extend(listen(&mut s, &mut hands, 0.3));
        if heard
            .iter()
            .any(|id| lines::TINKER_DOWN.iter().any(|l| l.id == *id))
        {
            return;
        }
    }
    panic!("no word from Tinker-7: {heard:?}");
}
