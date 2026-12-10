//! The script as JSON, for the voice tools: every line's id, speaker and
//! words. `cargo run -p hd_sim --example script > lines.json`.

use hd_sim::lines::LINES;

fn main() {
    let quote = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
    println!("[");
    for (k, l) in LINES.iter().enumerate() {
        println!(
            "  {{\"id\": {}, \"speaker\": {}, \"text\": {}}}{}",
            quote(l.id),
            quote(l.speaker.name()),
            quote(l.text),
            if k + 1 < LINES.len() { "," } else { "" }
        );
    }
    println!("]");
}
