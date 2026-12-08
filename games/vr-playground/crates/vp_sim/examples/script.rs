//! Prints every spoken line as JSON for the voice tools:
//! `cargo run -p vp_sim --example script > games/vr-playground/tools/voices/lines.json`.

fn main() {
    print!("{}", vp_sim::lines::to_json());
}
