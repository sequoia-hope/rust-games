# Holodeck (working title)

A VR adventure for a Quest 1 with Touch controllers. Day one: a shuttle
brings you down to the Institute's glass pavilion; you sign in with an X,
are issued a watch whose arrow leads you to Deck 7, and walk through its
arch into open country: a trail of ranges (balloons, drifting balloons,
a case on a ledge to rope and haul down, paper birds, a bell on the
ridge). Then the program ends, and you are standing in the middle of a
bare room. Lunch is in the cafeteria: a tray, four pans, a cook, and
three bites at a table by the window. West of the pavilion the land
falls away, and the hill is built down in levels to yards in the valley:
the pavilion is only the top of the place (an overlook by the pad, and
the pavilion's upper floor, look out over it).

Two more decks are in the menu: **Deck 5**, a mining suit whose arms are
tentacles, at an ore belt; and **Deck 6**, the Yard, where you climb a
rock face by its holds, let go and fall, get over the top, and then take
a line gun whose hook pulls you up the next two rocks.

The game is built a level at a time (`docs/PLAN.md`); the design is
`docs/DESIGN.md`. The hands, the bow and the rope are the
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
- **Climbing** (Deck 6): close a hand (grip) on a yellow hold or the
  edge of a rock and pull it down: you go up. Open both hands and you
  fall; with your head at a ledge and your feet not far under it, you
  are stood up on it instead. The line gun's trigger fires its hook: it
  holds only in the orange plates, and then pulls you up.
- **Getting about**: push either stick forward for a teleport arc, let go
  to go; the right stick flicks a turn. Not in the shuttle until it has
  landed.
- **At the desk**: close a hand on the pen and draw on the sheet. The
  watch goes on when it is held against the other wrist.
- **The watch**: raise that wrist and look at it for the objective, and
  an arrow floating over it that points the way, with the metres to go.
- **At lunch**: take a tray in one hand, a handful from each pan with the
  other and put it on the tray; at a table, pick food up and bring it to
  your mouth.
- **B or Y** hides the words for the line being said (again, and they
  are back; the next line shows). They do nothing else.
- **The menu button**, or **a click of the left stick** while it is not
  pushed, opens the menu: say that again, back to where this part began,
  start over, skip to a later day. The stick's click is the one that
  works in the Linux program under SteamVR, which keeps the menu button
  for its own dashboard.

`dev.txt` in `/sdcard/Android/data/games.holodeck.quest/files/` sets
options for a run, one `key=value` a line: `beat=` to start at one
(`descent`, `disembark`, `signin`, `watch`, `finddeck`, `arrive`,
`balloons`, `drift`, `ledge`, `birds`, `bell`, `reveal`, `lunch`,
`serve`, `eat`, `daydone`); `stats=1`,
`scale=`, `msaa=`, `ffr=`; `hands=1` (logs each hand as the runtime
gives it, and a line at each change of what the game has from the
controllers and where it put the player); `xr_loader=meta|khronos|system` (the way
to the runtime tried first) and `eyes=msaa|multiview|each` (the way the
eyes are drawn, if the driver can), to try on a Quest what another
headset will need; and any of the playground's `Tuning` numbers.

The APK carries the Khronos OpenXR loader, for the Steam Frame
(`docs/steam-frame.md` at the repo root).

## On Linux

The same game as a plain Linux program, in the headset of the system's
OpenXR runtime (a desktop's, or SteamOS in a headset): the same loop as
the APK's, with no window of its own.

```sh
cargo build --release -p hd_quest --bin holodeck
target/release/holodeck assets=games/holodeck/audio      # XR_RUNTIME_JSON=<manifest> for a runtime that is not the active one
```

Its arguments are `dev.txt`'s settings as `key=value` (a `dev.txt` in the
folder it is started in is read too), and `assets=<dir>`, the folder of
the recorded lines and sounds (`audio/` here): by default `audio` beside
the program, else in the folder it is started in. It writes what the APK
writes to logcat on standard error. It draws with Vulkan where the
runtime gives a Vulkan session (1.1 with multiview), and else with
OpenGL ES, on EGL (`XR_MNDX_egl_enable`: Monado has both); `gfx=vulkan`
or `gfx=gles` asks for one and stops without it. `cargo run -p pk_xr
--example probe` lists everything about a runtime.

For a headset (arm64: SteamOS on a Quest 1, a Steam Frame),
`./linux.sh` builds `dist/linux/holodeck-aarch64/`: the program, its
`audio/`, `xr-probe` and `holodeck-quest1-steamos.sh`. Copy the folder
over and run `./xr-probe` there first on a headset this has not met
(`docs/steam-frame.md` at the repo root), then `./holodeck` from inside
it.

On a Quest 1 with SteamOS (2026-12-27) it draws, on Vulkan: OpenGL ES
gets a session there and no images. Start `./holodeck-quest1-steamos.sh`
(over ssh, or as a non-Steam game in Steam's library: "Holodeck
(native)" on the owner's headset): it sets what a SteamVR client needs
on that system, starts the game at `scale=0.7` and keeps its log in
`holodeck.log` beside it; more options go after its name. At that size
(1048 × 1164 an eye, 4 samples, foveated) it holds the panels' 72 frames
a second in every beat tried, with the panels on and SteamVR's dashboard
hidden (the first figure here, 35, was measured with the dashboard up).
The APK in that system's Encore (`./quest.sh`, the APK copied to
`~/Downloads`, added in Encore, started from Steam) draws 1216 × 1344
and has over half its frames reprojected in the opening scene; the
native one at that size is as smooth with `scale=0.82 ffr=3`
(`crates/engine/docs/DECISIONS.md`, D15, has the table).

The owner's first tries of the native one (2026-12-27) had choppy sound
and no hands. The sound is fixed (measured from the headset's output).
The hands: that system's SteamVR gives a controller's position without
vouching for it, and the game threw it away, so nothing was drawn and no
teleport arc had a hand to start from; `pk_xr` takes it now. Proved with
nobody in the headset, on controllers its driver simulates:

```sh
B=../../crates/engine/pk_xr/quest1-bench.sh
$B put dist/linux/holodeck-aarch64
$B worn on
$B run holodeck-aarch64 holodeck --seconds 24 \
    --press "left connected 28" --press "right moving 28" \
    --press "left stick-y 1 3 3" --press "right stick-y 1 3 9" \
    --press "right trigger 1 1 14" --press "left grip 1 1 16" -- hands=1 beat=arrive
$B worn off
```

The log then has both hands *located*, the right one following the
simulated swing, each stick push *aiming at a good spot* and the rig
moved when it is let go, and the trigger and grip. The log's
`controllers:` lines say what SteamVR makes of each hand in any run.
`./linux.sh --arch x86_64` is the same folder for a desktop.

Without a headset: `frames=<n>` ends the run after that many frames and
`shot=<file.png>` writes the last one's two eyes, read back from the
runtime's own image, so a simulated headset will do (Monado's:
`crates/engine/pk_xr/README.md`, *On Linux*). Tried that way only
(2026-12-27): the picture is right, drawn each of the three GLES ways
and with Vulkan (the same scenes side by side, the doorway into a
program among them). Monado's simulated headset has no controllers:
the hands were proved on the Quest 1 (above).

## Without a headset

Pictures of any beat, from where the player stands, with the frame's
draw calls and triangles:

```sh
S=target/debug/holodeck-quest-shot            # cargo build -p hd_quest --bin holodeck-quest-shot
$S shots/x.png beat=ledge
$S shots/x.png beat=descent t=8               # eight seconds into the way down
$S shots/x.png beat=balloons                  # the deck as a place
$S shots/x.png beat=finddeck scene=wrist      # the watch raised, its arrow
$S shots/x.png beat=signin do="grab right pen; stroke 23,23 77,77; look sheet"
```

`do=` is the scripted body below doing those verbs first: the picture is
what its eye sees after the last.

**Playing it** (`holodeck-quest-play`): a scripted body with a head and two
controllers plays through the same inputs the headset gives, one verb at a
time, and says what a player would have seen, heard and felt.

```sh
P=target/debug/holodeck-quest-play            # cargo build -p hd_quest --bin holodeck-quest-play
$P help                                       # what the body can do
$P /tmp/run new skill=2                       # put the headset on, in the shuttle (skill: aim error, degrees)
$P /tmp/run do look bench                     # one verb; prints what happened and a picture's path
$P /tmp/run run playtests/arrival.txt         # or a file of verbs
$P /tmp/run film                              # the whole run as film.mp4 with subtitles (needs ffmpeg)
$P /tmp/run report                            # times in each beat, arrows, hauls, lines heard
```

A session is a folder holding its verbs; every call replays them from the
start, so a session can be picked up at any time and two people can branch
one by copying the folder. The body knows nothing of the objective: it
draws a line on the sheet between two points it is given (`stroke`),
brings a hand to a place on itself (`bring right left-wrist`), takes one
teleport the way its watch points (`follow`), walks a step on its own
feet (`step ahead 1.5`, `step to pan-of-tofu`: through the arch, along
a counter with a loaded tray), puts what it holds onto something (`put
left tray`). `playtests/*.txt` are whole runs the tests play (`cargo
nextest run -p hd_quest --test playthrough`): `arrival` and
`arrival-fumbler` are day one from the shuttle to lunch eaten.
`tests/sightlines.rs` stands a player at every beat and checks that no text is in the way of what they look at or
reach for. `docs/PLAYTESTS.md`
has what blind players made of the game, and how to run them again.

## Not yet

Day one has not been worn. What only a headset can say: whether the
descent is comfortable (the world moves, the cabin does not), whether
the pen writes where the hand thinks it is, whether the watch goes on
without thought, whether the crowd reads as people and the range as a
place, whether the room's reveal lands, whether food can be picked off
a tray by a real hand, and how loud everything is. See `docs/PLAN.md`.
