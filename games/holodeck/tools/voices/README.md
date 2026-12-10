# Holodeck Character Voices

Recorded dialogue for Holodeck's characters (`guide` / Tamsin, `pilot`,
`clerk` and `cook`), generated with Qwen3-TTS (`VoiceDesign` for mood references,
`Base` ICL cloning with `"timbre": "anchor"` for lines) by wrapping
`games/vr-playground/tools/voices/*.py` via `_env.py`.

| Character | Candidate | Moods |
|---|---|---|
| `guide` (Tamsin) | `tamsin-crisp` | `breezy` (anchor), `brisk`, `offhand-dark`, `urgent` |
| `pilot` | `pilot-easy` | `easy` (anchor), `plain` |
| `clerk` | `clerk-bright` | `welcoming` (anchor), `dry` |
| `cook` | `cook-canteen` | `gruff` (anchor), `pleased` |

## Updating the script

Regenerate `lines.json` whenever `crates/hd_sim/src/lines.rs` changes, and
ensure any new line IDs have entries in `moods.json`:

```sh
cargo run -j 2 -q -p hd_sim --example script > games/holodeck/tools/voices/lines.json
```

## Full pipeline (GPU)

Run from `games/holodeck/tools/voices` (needs a CUDA GPU with ~8 GB
free). `TTS` and `ASR` are the Python interpreters of the two
environments the playground's voice pipeline uses
(`games/vr-playground/tools/voices/README.md` says what each needs); on
a shared machine, book the job in its core queue:

```sh
cd games/holodeck/tools/voices
TTS=<the speech environment's python>
ASR=<the recognition environment's python>
bash -euo pipefail -c "$TTS design.py && $TTS compare.py && $ASR check.py --refs && $TTS render.py && $ASR check.py && $TTS compare.py --lines"
```
