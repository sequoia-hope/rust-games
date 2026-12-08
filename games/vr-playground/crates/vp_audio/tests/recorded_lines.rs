//! The recordings in `audio/voices/` cover the script: every line in
//! `vp_sim::lines::ALL` has a clip recorded from its current words, so none
//! of them falls back to babble in the game. A line whose words change fails
//! here until it is recorded again (`tools/voices/README.md`).

use vp_audio::clips::{ClipBank, load_clips, read_from};
use vp_sim::lines;

#[test]
fn every_script_line_has_a_current_recording() {
    let audio = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../audio");
    let bank = ClipBank::new(lines::ALL.len());
    let loaded = load_clips(&bank, &read_from(audio));
    let missing: Vec<&str> = lines::ALL
        .iter()
        .enumerate()
        .filter(|(k, _)| !bank.has(*k))
        .map(|(_, l)| l.id)
        .collect();
    assert!(
        missing.is_empty(),
        "{loaded}/{} lines recorded; not recorded from their current words: {missing:?}",
        lines::ALL.len()
    );
}
