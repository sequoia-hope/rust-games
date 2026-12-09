# Holodeck (working title)

A VR adventure for a Quest 1 with Touch controllers. You arrive at Deck 7
for orientation: a bow, three balloons, a rope arrow, and the Rule (what
the deck makes, the deck unmakes at its door). Then main power goes, the
Rule goes with it, and there is a river outside with a hut in its way.

The first milestone is one deck and one river (`docs/PLAN.md`); the design
is `docs/DESIGN.md`. The hands, the bow and the rope are the
[VR Interaction Playground](../vr-playground/)'s, shared, not copied.

## Play it

```sh
./quest.sh --install            # build, sign and install on the headset adb sees
adb logcat -s Holodeck          # every line said, beat, teleport; frame times with stats=1
```

- **Hands**: grip to take things; the bow stays in the hand (squeeze and
  hold to let it go). Reach over your shoulder and grip for an arrow; with
  **X or A held on the bow hand** it is a rope arrow. Nock it, pull, let go.
- **A rope arrow's line** hangs by the bow: close a hand on its end and
  haul, hand over hand. The bow goes over your shoulder while its hand is
  on the line, and comes back.
- **Getting about**: push either stick forward for a teleport arc, let go
  to go; the right stick flicks a turn.
- **The menu button** opens the menu (say that again, back to the arch,
  start over). **Raise an empty wrist** and look at it for the objective,
  and the water's clock once it is rising.

`dev.txt` in `/sdcard/Android/data/games.holodeck.quest/files/` sets
options for a run, one `key=value` a line: `beat=river` (start at
`arrive`, `balloons`, `haul`, `rule`, `return`, `incident`, `river`,
`hauling`, `saved` or `lost`), `stats=1`, `scale=`, `msaa=`, `ffr=`, and
any of the playground's `Tuning` numbers.

## Without a headset

Pictures of any beat, from where the player stands:

```sh
cargo run -p hd_quest --bin holodeck-quest-shot -- shots/x.png beat=river
```

**Playing it** (`holodeck-quest-play`): a scripted body with a head and two
controllers plays through the same inputs the headset gives, one verb at a
time, and says what a player would have seen, heard and felt.

```sh
P=target/debug/holodeck-quest-play            # cargo build -p hd_quest --bin holodeck-quest-play
$P help                                       # what the body can do
$P /tmp/run new skill=2                       # put the headset on (skill: aim error, degrees)
$P /tmp/run do look bench                     # one verb; prints what happened and a picture's path
$P /tmp/run run playtests/expert.txt          # or a file of verbs
$P /tmp/run film                              # the whole run as film.mp4 with subtitles (needs ffmpeg)
$P /tmp/run report                            # times in each beat, arrows, hauls, lines heard
```

A session is a folder holding its verbs; every call replays them from the
start, so a session can be picked up at any time and two people can branch
one by copying the folder. `playtests/*.txt` are whole runs the tests play
(`cargo nextest run -p hd_quest --test playthrough`). `docs/PLAYTESTS.md`
has what blind players made of the game, and how to run them again.

## Not yet

Nothing has been tried in a headset: the feel of the haul, the reach of
the arc across the meadow, the size of the text and the loudness of the
voices are the first things to check there. See `docs/PLAN.md`.
