# sb_quest: Snowboarding in the headset

The flat game's mountain, ridden in first person in a standalone Quest
(made for the Quest 1: a Snapdragon 835, 72 Hz). It is the same simulation
(`sb_sim`: the courses, the rider's physics, tricks, the CPU rival), drawn
by a small GLES renderer in both eyes at once on `pk_xr`, the kit's headset
shell. No Bevy: the headset's GPU is a hundredth of a desktop's.

## Build and install

```sh
./quest.sh --install        # from games/snowboarding
```

writes `dist/quest/snowboarding-quest.apk`, signed with Android's debug key,
and installs it on the Quest `adb` sees (`QUEST_SERIAL` picks one if there
are several). It needs `cargo-ndk`, `rustup target add aarch64-linux-android`
and an Android SDK with an NDK (`crates/engine/pk_xr/README.md`). The
headset must be in developer mode; the app is in the library under
*Unknown Sources*.

## Riding

You stand on the board at the gate, the menu in front of you. Choose with a
stick; A or a trigger starts. **Where you stand and the way you face when
you press Start is the middle of the board and straight down the hill**:
face it square on, or stand sideways on as on a real board and look down the
hill over your shoulder. A stick's click takes your place again mid-run.

| | body | controller |
|---|---|---|
| Carve | lean your head to the side (16 cm is a full carve; tilting it helps) | either stick, left and right |
| Tuck | lean ahead | stick up |
| Brake | | a trigger, or stick down |
| Jump | crouch 20 cm to charge, spring up to pop | hold A or X, let go |
| Spin, flip (in the air) | | stick left and right, up and down |
| Grab (in the air) | | squeeze a grip: the hand, and whether it reaches ahead or behind, picks the grab; or point a stick as you squeeze |
| On the board or chase view | | B or Y |
| Stand here, face this way | | a stick's click |
| Back to the menu | | Menu |

Both columns are always on: a seated player rides on the sticks and A. In
the air the body's lean is ignored (a body still leaning from the carve it
took off from would spin every jump); only the sticks spin and flip. The
landing assist is on (`assist`).

The controllers buzz with the edge on the snow (the side you carve on), on
a jump, a landing and a wipeout. The sound is made as it is heard: wind by
speed, the edge, landings, the countdown and chimes, under Ten-Eighty FM,
the flat game's station from the same music engine. The announcers are not
in the headset yet.

## What is done for comfort

- The view **never rolls or pitches**: the horizon stays level on any slope,
  through a spin, a flip or a tumble. Those are seen on the board under
  you, not done to your eyes.
- It **turns only with the course**, slowly: it looks down the course's own
  direction, a third of the way toward where you are heading (`follow`,
  never more than `follow_max` off the course), at no more than `turn_rate`
  (69°/s). Carving moves you across a steady view.
- The **floor follows the board through a spring** (`ride_stiffness`,
  `ride_ease`, `ride_heave`, `ride_slack`): the legs take the moguls, a
  kicker's lip and a landing, so the view sinks toward the board and comes
  back instead of stepping with it.
- The **edge of the view darkens** while the view turns fast and through a
  tumble (`comfort`, 0 turns it off).
- The words are placed round where you stand, never fixed to your face: the
  dash low under the line down the slope, callouts over it.
- **Chase view** (B) floats you behind the rider instead.

Every one of those numbers is in `src/tuning.rs`.

## `dev.txt`

A file of `name=value` lines in the app's external files
(`/sdcard/Android/data/games.snowboarding.quest/files/dev.txt`), read at
start:

| | |
|---|---|
| any name in `Tuning::NAMES` | that number of the feel (`follow=0`, `comfort=1`, `lean_full=0.12`, `music=0` …) |
| `course=crystal\|timber\|avalanche\|pipe`, `mode=time\|race\|trick`, `rider=0..3`, `view=ride\|chase` | what the menu starts on |
| `demo=body\|sticks` | a scripted player rides run after run: frame times on a headset nobody is wearing |
| `stats=1` | a line in logcat (`adb logcat -s Snowboarding`) every 360 frames: frames a second, late frames, CPU time, draw calls and triangles |
| `scale=`, `msaa=`, `ffr=` | the eyes' resolution scale, MSAA samples, and fixed foveation level |

## Without a headset

```sh
# Pictures of the frames the headset would draw:
cargo run --release -p sb_quest --bin snowboarding-quest-shot -- out.png \
    course=timber mode=race secs=12 look=0,-40 view=ride
# Whole runs by a scripted player, and how calm the view stayed:
cargo run --release -p sb_quest --bin snowboarding-quest-play -- style=body
```

`snowboarding-quest-shot` draws the frame after `secs` of a scripted ride
(`screen=menu` and `screen=results` are the other screens), and compiles the
two-eye programs where the desktop's GLES has multiview, so the headset's
GLSL is checked before it meets a headset. `snowboarding-quest-play` rides
every course from the menu to the results with a scripted head and hands
(`src/pilot.rs`: by leaning and crouching with a head that takes time to get
anywhere, or on the sticks) and prints, a run: time, score, wipeouts, the
fastest the view turned, and how hard the floor was pushed. Both take any
tuning number as `name=value`. `tests/rides.rs` holds the same runs as
checks.

On 2026-12-25, with the defaults (`style=body`, time attack):

| Course | Time | Wipeouts | View's fastest turn | Floor, riding (peak) |
|---|---|---|---|---|
| Crystal Ridge | 1:21.99 | 0 | 10°/s | 76 m/s² |
| Timber Run | 1:12.19 | 0 | 14°/s | 100 m/s² |
| Avalanche Bowl | 1:11.56 | 0 | 23°/s | 100 m/s² |
| Half Pipe | 0:31.17 | 0 | 16°/s | 20 m/s² |

The sticks ride them in 1:25.75, 1:14.85, 1:18.30 and 0:30.99.

## Not yet seen in a headset

None of it has been worn: no headset was attached when it was written. What
the tools above cannot tell, and a first session should:

- **whether it is comfortable**: the floor's spring is a guess (the peaks
  above are a kicker's lip; the biggest landings push harder, briefly), and
  so are `follow` and `comfort`;
- **whether leaning feels like carving**, and whether `lean_full` and
  `crouch_down` suit a real body;
- **the frame rate**: a frame is at most about 100,000 triangles in some
  120 draw calls (`world::tests::a_frame_fits_a_headset`), a guess at a
  Quest 1's budget; `stats=1` and `demo=body` give the truth, and
  `scale=`, `msaa=` and `ffr=` are the first levers;
- loudness, and whether the radio keeps up on the headset's CPU (it is made
  30 times faster than heard on the desktop; `music=0` turns it off).

## Layout

| | |
|---|---|
| `play.rs` | the head and controllers to `sb_sim::Input`, the menu, the run, the results; the rig (where the room sits in the world); cues for the sound and the hands |
| `tuning.rs` | every number of the feel |
| `pilot.rs` | the scripted player, and a run's report |
| `world.rs` | the course as chunks of snow at three levels of detail with their trees, the gates and kickers, the peaks; each course's light |
| `mesh.rs`, `scene.rs` | triangles by hand; the riders' parts and the player's hands, placed |
| `text.rs`, `hud.rs` | the font's sheet (Rajdhani, drawn once with `pk_canvas`); the panels |
| `render.rs`, `glsl/`, `draw.rs` | GLES 3, both eyes in one multiview pass; the frame put together |
| `audio.rs` | the mixer and the radio |
| `app.rs` | Android's loop |
| `android/` | the manifest |
