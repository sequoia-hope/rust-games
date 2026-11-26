//! Harmonic consistency checks for classical minor-mode progressions.

use music::generator::profile::{CLASSICAL, resolve_profile};
use music::generator::theory::{AEOLIAN, HARMONIC_MINOR, progression};

const NATURAL_MINOR_PCS: [i32; 7] = [0, 2, 3, 5, 7, 8, 10];
const HARMONIC_MINOR_PCS: [i32; 7] = [0, 2, 3, 5, 7, 8, 11];

fn is_exempt(tok: &str) -> bool {
    tok.starts_with("V/") || tok.starts_with("V7/") || tok == "♭II"
}

fn in_minor_scales(pcs: &[i32]) -> bool {
    pcs.iter().all(|pc| NATURAL_MINOR_PCS.contains(pc))
        || pcs.iter().all(|pc| HARMONIC_MINOR_PCS.contains(pc))
}

#[test]
fn classical_minor_progressions_stay_in_minor() {
    let sub_names = ["baroque", "chamber", "minimal"];
    let mut failures = Vec::new();

    for seed in 0..3u32 {
        let p = resolve_profile(&CLASSICAL, seed);
        let sub = sub_names[seed as usize];
        for &(prog_str, _) in p.minor_progs {
            let toks: Vec<&str> = prog_str
                .split(['–', '-', ' '])
                .filter(|s| !s.is_empty())
                .collect();
            let aeolian = progression(prog_str, &AEOLIAN)
                .unwrap_or_else(|| panic!("{sub}: failed to parse {prog_str:?} in AEOLIAN"));
            let harmonic = progression(prog_str, &HARMONIC_MINOR)
                .unwrap_or_else(|| panic!("{sub}: failed to parse {prog_str:?} in HARMONIC_MINOR"));
            assert_eq!(toks.len(), aeolian.len());
            assert_eq!(toks.len(), harmonic.len());

            for ((&tok, aeo), harm) in toks.iter().zip(&aeolian).zip(&harmonic) {
                if is_exempt(tok) {
                    continue;
                }
                let pcs_aeo = aeo.pcs();
                let pcs_harm = harm.pcs();
                let ok = in_minor_scales(&pcs_aeo) || in_minor_scales(&pcs_harm);
                println!(
                    "{sub}\t{prog_str}\t{tok}\taeolian={pcs_aeo:?}\tharmonic={pcs_harm:?}\tok={ok}"
                );
                if !ok {
                    failures.push(format!(
                        "{sub} minor_progs {prog_str:?} chord {tok:?}: aeolian pcs {pcs_aeo:?}, harmonic minor pcs {pcs_harm:?} outside C natural/harmonic minor"
                    ));
                }
            }
        }
    }

    assert!(
        failures.is_empty(),
        "classical minor progressions contain major/non-minor chords:\n{}",
        failures.join("\n")
    );
}
