# rv_quest: Rover in the headset

Rover in its workshop and yard, or on the test pad, in a standalone Quest (made for the Quest 1: a
Snapdragon 835, 72 Hz), the same simulation as the desktop client and the
training environment (`rv_sim`), drawn by a small GLES renderer in both eyes
at once on `pk_xr`, the kit's headset shell. No Bevy: the headset's GPU is a
hundredth of a desktop's (docs/DECISIONS.md, R3).

## Build and install

```sh
./quest.sh --install        # from games/rover
```

writes `dist/quest/rover-quest.apk`, signed with Android's debug key, and
installs it on the Quest `adb` sees (`QUEST_SERIAL` picks one if there are
several). It needs `cargo-ndk`, `rustup target add aarch64-linux-android`,
and an Android SDK with an NDK (`crates/engine/pk_xr/README.md`). The
headset must be in developer mode; the app is in the library under
*Unknown Sources*.

## Two ways to be there

- **Stand** (the start): on the pad beside Rover, at its own scale, the way
  you stand by the real robot with its remote. Walk round it in the room.
  The right stick flicks a 30° turn; its click brings you back beside Rover
  (and a new spot does too). In the play area (Guardian), the floor is the
  pad's; without one, your eyes are taken as 1.6 m up.
- **Ride** (A): on Rover's mast, where its sensor head looks from. The way
  you face when the ride starts is Rover's forward. The horizon stays level
  while Rover pitches and rolls; the left stick's click turns on tilt, which
  rides with it (strong stuff). The seat's height is smoothed over 60 ms so
  the suspension's chatter is not in your head.

## Controls

| | |
|---|---|
| Right trigger, left trigger | Forward, back (proportional) |
| Left stick | Steer (and drive, up and down, with no trigger held) |
| Left grip | The workshop's door, up or down |
| Right grip, held | Crawl: a third of the speed |
| A | Stand or ride |
| B | Steering mode: skid, front, four-wheel |
| X | The next spot: workshop, yard, lounge, rock garden, forest road, grove, highway gate, then the test pad's start, ramp, ledges, rocks, bumps, wall |
| Y | Back to the spot |
| Menu | Pause |
| Right stick, left or right | Turn 30° |
| Right stick click | Stand beside Rover again |
| Left stick click | Riding: level or tilting with Rover |

The controllers buzz when the belly hits and on hard landings.

## Pictures without a headset

```sh
cargo run --release -p rv_quest --bin rover-quest-shot -- out.png \
    spawn=rocks stance=stand drive=0.5,0.2 secs=3 look=-15,-30
```

draws the frame the headset would after `secs` of the controls held, with
the same renderer, headless (Linux, EGL), one eye at 90°. `stance=ride`,
`mode=front`, `tilt=1`, `head=x,y,z` (in the room), `w=`, `h=`, `fov=`. It
also compiles the two-eye (multiview) programs where the desktop's GLES has
`GL_OVR_multiview2`, so their GLSL is checked before it meets a headset.

## On the headset

`dev.txt` in `/sdcard/Android/data/games.rover.quest/files/` holds
`key=value` lines for a test run: `stance=ride`, `spawn=<name>`,
`mode=<steering>`, `stats=1` (frame times in logcat), `scale=` (on the
eyes' recommended size), `msaa=` (4), `ffr=` (foveation, 0 to 3; 2). Logs:
`adb logcat -s Rover`.

## Not yet

A HUD (speed, mode): notices go to logcat for now. Sound. Seeing your hands
(the controllers' poses are read but not drawn).
