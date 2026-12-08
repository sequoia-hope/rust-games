# Character voices: Maren Ridgekeeper and Tinker-7

Real recorded dialogue for the minigames' two characters, made the way
Midnight Playground's radio DJs (`games/midnight-playground/tools/dj-voice/`)
and Snowboarding's announcers (`games/snowboarding/tools/announcers/`) were:
Qwen3-TTS designs a voice from a written description, then clones it for
every line. Read the announcers' `voices.json` "about" for the lessons
behind the choices here.

What is new here is **mood**. Each character speaks in four moods:

| Character | Moods |
|---|---|
| `maren` | `warm`, `urgent`, `proud`, `wry` |
| `tinker7` | `chipper`, `anxious`, `proud`, `apologetic` |

Every line in `lines.json` names its mood. `design.py` records one
reference clip per mood in the chosen voice, and `render.py` clones each
line from its mood's reference. The clone copies the reference's delivery
as well as its voice, so a line sounds like that mood. With `"timbre":
"anchor"` (both characters), the clone takes its speaker embedding from the
anchor mood instead, so the timbre stays one person across moods: this
pulled Maren's moods from 0.17-0.59 to 0.43-0.77 alike (`compare.py --lines`).

## Files

| File | What |
|---|---|
| `lines.json` | The script: `{"clips": [{"id", "who", "mood", "text"}]}`. It is generated from the game's lines in `vp_sim`; for now it holds sample lines. |
| `voices.json` | The characters, their moods (ref_text and delivery), the candidate voices, the chosen ones, Tinker-7's robot timbre, and per-line seeds (`clip_seeds`). Its "about" explains every field. |
| `design.py` | Makes `voices/<candidate>--<mood>.flac` (the references), and `voices/design.json` (seed, length, pace, pitch, likeness to the anchor mood) |
| `render.py` | Records every line into `../../audio/voices/<id>.wav` (IMA ADPCM, 24 kHz mono, what the headset plays), plus `index.json`, plus `preview/<id>.mp3` (git-ignored) to listen to |
| `check.py` | Transcribes each clip with Qwen3-ASR; `voices/check.json` (score and transcript per clip), `voices/check.txt` (the failures) |
| `compare.py` | Speaker likeness: each candidate's moods to each other, and to the other games' voices; `voices/compare.json` |
| `common.py` | Shared paths, levelling, encoding, and `robot()` (Tinker-7's timbre) |
| `../voices.html` | The listening page: every mood reference and every line, with the metrics |

## Running

Python environments: the TTS one for `design.py`, `render.py` and
`compare.py`; the ASR one for `check.py`. All four need the GPU. Book it,
and run from this folder:

```sh
cd games/vr-playground/tools/voices
TTS=/mnt/carson/qwen3-speech-bench/tts-venv/bin/python
ASR=/mnt/carson/qwen3-speech-bench/asr-venv/bin/python
R="$HOME/.claude/bin/reserve -c 4 -l vp-voices --"

$R $TTS design.py            # missing mood references of the chosen voices
$R $TTS render.py            # every line that is new or changed
$R $ASR check.py             # do the clips say their lines?
$R $TTS compare.py           # are the moods one person? unlike other games' voices?
```

Every script only does what is missing or changed, so it is safe to run
again. `--help` on each lists its options. The common ones:

- `design.py maren-cedar--wry`: redesign one mood reference. Name a
  candidate alone to redesign all four of its moods. `--seed N` and
  `--tries N` override voices.json for this run; `--all` designs the
  candidates that aren't chosen too.
- `render.py --only <id-part>`: re-record matching lines. Add `--seed N`
  for a different take, and write a seed worth keeping into voices.json
  `clip_seeds`. `--who maren` limits a run to one character, `--force`
  re-records everything.
- `check.py --refs`: check the mood references themselves.
- `compare.py --lines`: compare the recorded lines' moods, not the
  references (`voices/compare-lines.json`).

## Changing a voice

| To change | Edit | Then run |
|---|---|---|
| A mood's delivery or reference text | `characters.<who>.moods.<mood>`, or a candidate's own `moods.<mood>` override | `design.py <cand>--<mood>`, then `render.py`. It re-records that mood's lines, because the reference's hash changed. |
| A voice's description | `candidates.<cand>.instruct` | `design.py <cand>`, then `render.py` |
| Which candidate is used | `characters.<who>.chosen` | `design.py`, then `render.py` |
| One bad line | nothing | `render.py --only <id> --seed <n>`, then keep `<n>` in `clip_seeds` |
| Tinker-7's metal | `characters.tinker7.robot` | `render.py --who tinker7 --force` |

`render.py` refuses to clone from a reference whose ref_text has changed
since it was designed: a reference must say exactly its ref_text, or
cloning babbles.

## Listening

`tools/voices.html` loads `voices/*.json`, `../audio/voices/index.json` and
the `preview/` mp3s. Serve the game's folder the registered way and open
`/tools/voices.html`. The previews are git-ignored: after a fresh clone,
`render.py --preview-only` rebuilds the line previews from the committed
wavs, and `design.py --preview-only` rebuilds the reference previews.
