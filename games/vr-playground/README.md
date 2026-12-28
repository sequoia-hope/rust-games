# VR Interaction Playground

A room of stations for trying hand interactions in a standalone headset
(Quest 1), each one a single kind of interaction to get right:

| # | Station | What it proves |
|---|---|---|
| 1 | Hand bench | physical hands: they stop at the bench and the wall (a ghost shows where the controller is), and press three buttons that light their lamps |
| 2 | Prop table | grab where you touch, carry, throw (the controller's recent velocity); squeeze a can hard to crush it; let go of the bucket over your head to wear it |
| 3 | Gravity-glove range | point at a prop on the shelves (2, 4, 6 m), close the hand to lock it, flick the wrist or pull back: it flies to your palm on an arc; keep the hand closed to catch. Catch rate per metre is logged (menu button) |
| 4 | Passthrough window | a window in the wall onto the real room, and a lens on a stand that shows the real room through it wherever you hold it |
| 5 | Floating orb | walk into the circle: the room fades away and the orb floats alone in your real room; grab it, let go, it drifts home |
| 6 | Whiteboard | three markers and an eraser on the tray: a marker snaps into a pencil grip wherever you take it; its tip on the board draws, the eraser rubs out. Each stroke's length, top speed and point spacing are logged; **Y** wipes the board |
| 7 | Door and drawer wall | a door, three drawers, a lever and a valve wheel, taken by their handles: each follows the hand along its hinge or rail, and settles into its detents when let go (the door latches, a drawer soft-closes, the lever snaps up or down and lights its lamp, the valve clicks and fills its gauge) |
| 8 | Armory | the pistol (it stays in your hand until you squeeze the grip again and hold it a moment) and its reload loop: fire, **A** drops the magazine (it falls clear), reach over your shoulder for a fresh one from the backpack (it sits upright in your fist however you took it), bring it near the foot of the grip and it seats, then close the other hand anywhere on the back half of the slide and pull it back a couple of centimetres (it glows while it wants racking; a bar across the back of the slide shows the rounds left). Take the pistol by the barrel with the other hand to pass it over; let go of it at a hip to holster it there. Let go of rounds over the shoulder to stash them, or at the back of the other wrist to pocket them |
| 9 | Target lane | steel plates at 2.5, 4 and 5.5 m: a hit knocks one flat, and they come back up once all are down. Hits out of shots at each distance are logged; the other hand on the pistol steadies it |
| 10 | Balloon archery | the bow from its rack in one hand (it stays there until you squeeze the grip again and hold it); close the other over your shoulder for an arrow, put its nock on the string, draw back and open the hand. Balloons drift 6 to 31 m out and pop (to a bullet too); pops by distance, and the draw, are logged |
| 11 | Harpoon tower | the harpoon from its stand (kept in hand like the pistol); a line shows where the hook would go, green into an orange anchor plate. The trigger fires it, and a hook that holds pulls you up to that platform (3, 6 and 10 m); bare walls refuse it |
| 12 | Minigame portals | two portal archways in the hub alcove (Beacon Ridge left, Relay Depot right): press a pedestal button or walk into a portal curtain to travel to either story minigame |
| 13 | Beacon Ridge | original story bow minigame (+120 m alpine dusk valley): a storm is closing the pass and a supply glider carrying the valley's medicine circles blind; light the way before the storm's clock runs out. Light beacons with flaming arrows (ignited in braziers/torches, fire spreads and collapses barriers), pull the drawbridge down toward you, shoot a rope arrow down from the cliff to the landing field and ride the line down (the bow rides on your back meanwhile), then light both landing beacons and watch the glider land and the village light up. Maren goes ahead to each part of the ridge with a beam of light over each next target; out of time, the glider turns back |
| 14 | Relay Depot | original story pistol minigame (-120 m twilight relay yard): blast padlocks off supply/breaker lockers, shatter barricades, clear 3 waves of unmanned patrol drones, dodge or shoot their stun orbs with your 3-pip wrist shield, and disable the heavy Carrier drone's 3 weak points while Tinker-7 guides you |

The real room shows through the headset's cameras (`XR_FB_passthrough`;
the Quest 1 has it), only where the picture is clear and only while it is
wanted.

## Controls

Walk, or teleport: push **either stick forward** to aim an arc from that
hand (blue lands, red doesn't; the stick's way turns where you'll face),
let go to go; the **right stick** flicks a 30° turn. **Grip** grabs and locks
the gloves; **trigger** curls the index finger. The face buttons belong to
the game alone (the lower one under the bow hand's thumb makes a rope arrow,
the pistol hand's drops the magazine): **no face button leaves a game or
changes station.**

Everything else is in the **menu**: press the **menu button** (left hand),
or click the left stick without pushing it (P37: SteamVR keeps the menu
button), and a small panel opens in front of you; point either hand at an item and
pull its trigger (the trigger fires nothing while the menu is open). Back to
the hub, next or previous station, put the props back (outside a game), or
repeat the instructions and restart the game (inside one); the same press
again, or Close, shuts it.

The two minigames need no buttons either: **picking up the bow (or the
pistol) starts the game**, **raising the back of your wrist to your eyes and
holding it there** (about half a second) shows the next step beside it,
**touching Maren (or Tinker-7)** with an empty hand makes them say it again,
a character too far away to read is **subtitled near you**, a button the
step needs **glows on your thumb**, and **walking through the glowing door**
behind the start leads back to the portals.

## Voices

Maren and Tinker-7 speak recorded lines. Every line either says is in one
table, `vp_sim::lines` (id, speaker, mood, words): the same words show as
subtitles and on the wrist. `cargo run -p vp_sim --example script >
games/vr-playground/tools/voices/lines.json` exports it for the voice tools
in `tools/voices/` (Qwen3-TTS, as Midnight Playground's DJs and
Snowboarding's announcers), which record `audio/voices/<id>.wav` (IMA ADPCM,
mono 24 kHz) and `audio/voices/index.json` (the words each clip was made
from). `quest.sh` puts `audio/` in the APK; the headset decodes the clips on
a low-priority thread at startup and plays each line from where its speaker
stands. A line with no clip, or whose clip was made from other words than the
table now has, babbles briefly as before. Edit a line's words and record it
again; keep ids stable.

The characters also answer what you do, from alternates never picked twice
running: Maren on an arrow at the beacon (unlit, close, or far off), Tinker-7
on each drone switched off, and either one, after 25 s without progress, with
a memory and then the next step.

## Build and run

```sh
./quest.sh --install            # build, sign and install on the headset adb sees
adb logcat -s Playground        # stations, catches, throws, frame times
```

`dev.txt` in `/sdcard/Android/data/games.vrplayground.quest/files/` sets
options for a run, one `key=value` a line: `station=3`, `stats=1`,
`passthrough=0`, `scale=`, `msaa=`, `ffr=`, and any `Tuning` number
(`catch_radius=0.2`, `pull_time=0.5`, `hand_pitch_deg=70`, …).

Pictures without a headset:
`cargo run --release -p vp_quest --bin playground-quest-shot -- shots/write.png scene=write`
(scenes `hands`, `aim`, `pull`, `lens`, `write`, `teleport` with
`aim=<yaw>,<pitch>` for its hand, `pistol`, `bow`, `harpoon`, `portals`,
`ridge-overview`, `ridge-panel`, `ridge-fire`, `ridge-zipline`,
`depot-overview`, `depot-panel`, `depot-drones`; `station=1..14`,
`stand=<x>,<z> face=<deg>` to stand anywhere, `bowstep=<n>` to start
Beacon Ridge with n objectives done, `storm=0..1` to bring its storm that
far in, `lit=<n>` to light its first n beacons,
`measure=1` for draw-call, triangle, and sim-step measurements).

Offline mixed audio (SFX + music):
`cargo run --release -p vp_quest --bin playground-quest-audio -- shots/bow.wav game=bow`
(`game=bow|gun`).
