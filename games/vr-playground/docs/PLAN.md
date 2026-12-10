# VR Interaction Playground

The owner's plan for the playground. It began as a claude.ai doc (2026-12-06); this file is now the canonical copy, kept up to date as stations land.

## Overview

The goal is a small VR test level, built on the rust-games engine, where each Half-Life: Alyx-style interaction gets its own station to prototype and tune. Alyx works because almost every object is physical, grabbable and responds the way your hands expect. Copying that feel means getting hand presence, grabbing and physics right first; every other interaction sits on top of those three.

Target hardware: Quest 1, as a native Android app on the kit's pk\_xr shell (OpenXR, a small GLES renderer of its own, no Bevy), built the same way as the Quest clients of Midnight Playground and Rover. Touch controllers give grip, trigger and thumb/index touch but no finger curl, so hand poses blend from those inputs. PC headsets such as the Index can come later through a desktop OpenXR path in pk\_xr.

## Alyx interaction catalog

About 30 distinct interactions, grouped by the system they lean on. Starred items are the ones you named.

| Group | Interaction | How it works in Alyx |
| --- | --- | --- |
| Hands | Physical hands | Hands are physics bodies that stop at walls and tables instead of clipping through; a ghost hand shows the real controller position. |
| Hands | Finger posing | Index finger curl drives each finger; hands pose around held objects. |
| Hands | Hand-on-hand | Two-handed grip on weapons and heavy objects; second hand steadies aim. |
| Grab | Pick up anything | Bottles, buckets, paint cans, cones: nearly every loose prop is grabbable. |
| Grab | Grab point snapping | Objects snap to authored grip poses (gun grip, pen, handle) rather than wherever your hand touched. |
| Grab | Throw | Release velocity comes from averaged hand velocity over the last few frames. |
| Grab | Gravity gloves pull\* | Point at an object to highlight it, hold trigger, flick wrist back; object launches in an arc to your hand. |
| Grab | Catch\* | Close hand as the object arrives; generous catch volume around the palm. |
| Grab | Bucket on head | Wearable props: buckets, cones and boxes sit on your head and block vision. |
| Tools | Pen and drawing\* | Marker tip leaves strokes on whiteboards and windows. |
| Tools | Multitool hacking | Hold tool to a panel, then solve 3D puzzles: trace wires through walls, rotate spheres, connect nodes. |
| Tools | Flashlight | Wrist-mounted light that follows the off hand. |
| Weapons | Gun handling\* | Pistol, shotgun and rifle held in hand with real aim; no crosshair. |
| Weapons | Magazine reload | Eject mag, reach over shoulder for a fresh one, insert into the well, rack the slide. |
| Weapons | Shotgun loading | Shells loaded one at a time; pump or flip-action by hand. |
| Weapons | Grenades | Pull pin or press button, cook, throw. |
| Weapons | Weapon upgrades | Attach upgrades at fabrication stations. |
| Inventory | Over-shoulder backpack\* | Reach behind your shoulder and release to stash ammo; reach back and grab to pull ammo out. |
| Inventory | Wrist pockets | Two wrist slots hold small items like syringes, grenades and batteries. |
| Inventory | Resin and ammo pickup\* | Pick up loose ammo and crafting currency and stash it. |
| Body | Health syringe | Grab from wrist pocket, press against your body, inject. |
| Body | Wrist health display | Glance at the back of your hand to read health. |
| Body | Respirator | Hold a mask to your face to survive spores and gas. |
| World | Doors and drawers | Grab the handle; door swings on a hinge, drawer slides on a rail. |
| World | Levers and valves | Pull levers, turn wheels and cranks with a grab-and-rotate. |
| World | Buttons and switches | Push with a fingertip; switches flip with a finger. |
| World | Crush can | Squeeze a soda can with grip and it deforms. |
| World | Combine fabricator | Insert resin, choose an upgrade by hand. |
| World | Piano and instruments | Playable piano keys respond to fingertip presses. |
| World | Batteries and power | Carry batteries to sockets to restore power. |
| Movement | Teleport and smooth | Arc teleport plus optional smooth locomotion; climbing ladders by grabbing rungs. |
| Movement | Crouch and peek | Physical crouching to look under, around and through gaps. |

### From The Lab: Longbow archery

Valve's The Lab adds one interaction worth stealing: the Longbow balloon archery. One hand holds the bow, the other reaches over the shoulder for an arrow, nocks it on the string, draws back and releases. Draw distance sets arrow speed, the string pulls tighter with rising haptic buzz, and arrows fly on a ballistic arc. Balloons drift and pop on hit, which makes them a forgiving, satisfying target.

Systems it needs: a two-hand grab (bow hand plus string hand), a socket to nock the arrow, draw distance mapped to launch speed, ballistic projectiles, and haptics that ramp with tension. The over-the-shoulder quiver reuses the backpack zone.

## Engine mapping

Eight core systems cover nearly the whole catalog. Build them in this order; each unlocks the rows below it.

| System | What it does | Unlocks | Rust notes |
| --- | --- | --- | --- |
| XR runtime | Headset pose, controller pose, buttons, finger curl, haptics | Everything | `pk_xr`: OpenXR on Android, own GLES renderer, APK via `apk.sh`; Touch controllers as plain data, so mappings are tested on desktop |
| Physics hands | Hand as a kinematic target driving a dynamic body via joint or PD controller | Hands, hand-on-hand, pushing buttons | Rapier joints or velocity-based tracking; tune so hands feel solid but never lag |
| Grab system | Grab volumes, authored grip poses, attach joint, release with velocity | Pick up, throw, catch, wearables | Velocity history ring buffer (\~5 frames) for throws |
| Pointer and pull | Raycast or cone cast from hand, highlight, flick gesture detection, ballistic launch | Gravity gloves, catch | Solve launch velocity so the arc lands at the hand; flick = angular velocity spike on wrist |
| Socket system | Named attach points that accept items by tag | Backpack, wrist pockets, mag wells, battery sockets, health syringe | Body-relative zones: behind shoulder, wrist, face, chest |
| Constrained objects | Hinges, sliders, rotary joints with limits and detents | Doors, drawers, levers, valves, slide rack, shotgun pump | Rapier revolute and prismatic joints with motor-based detents |
| Surface marking | Tip contact writes to a render texture | Pen and whiteboard | Raycast from tip, paint into a GPU texture per surface |
| Hand UI | Panels and readouts attached to the wrist | Health display, ammo count | Rendered in world space on the hand |

The gun is a good integration test: it combines grab poses, a socket (mag well), a slider (slide rack), a backpack pull and haptics in one object.

### Teleport locomotion

Teleport is a core system the whole game needs, not just the playground. Push the thumbstick forward and a parabolic arc leaves the controller; release and you land where it ends.

- **Arc:** a ballistic curve from the controller, stepped in short segments and raycast against level geometry until it hits something.
- **Valid target:** floor-tagged surfaces only, with a slope limit (about 30 degrees) and a capsule check for headroom. The arc and landing marker turn blue when valid and red when not.
- **Facing:** tilting the stick while aiming rotates the landing marker so you arrive facing that way, as in Alyx.
- **Arrival:** a quick fade or a short blink-dash to reduce motion sickness.
- **Extras:** snap turn on stick left and right, and an optional smooth-locomotion mode for players who prefer it.

### Harpoon grapple

A hand-held launcher fires a hook on a line. When it bites an anchor-tagged surface, pulling the trigger reels you in and sets you down on the ledge.

- **Aim:** a straight-line raycast with a reticle that lights up on valid anchor points, so players learn which surfaces take a hook.
- **Flight:** the hook and rope are visible in flight, with a short travel time so the shot feels physical.
- **Pull:** move the player rig along the line on an ease-in, ease-out curve, then mantle onto the platform edge. Keep the horizon level and add a light vignette during the pull for comfort.
- **Feel:** haptic kick on fire, a thunk on bite, and a steady rumble while reeling.
- **Options:** a manual mode where you reel by cranking or yanking the line hand over hand, for players who don't mind more motion.

## Playground design

The playground is one room-scale space, about 4 m by 4 m, ringed by waist-high benches. Each bench is a station that tests one system, so you can walk up, try it, and walk to the next without teleporting.

Stations in build order:

1. **Hand bench** – a table, a wall and a row of buttons. Tests that hands collide, stop at surfaces and press buttons cleanly.
2. **Prop table** – bottles, cans, a bucket and blocks. Tests grab, throw, crush and wearing the bucket.
3. **Gravity glove range** – props on shelves 2 to 6 m away. Tests highlight, flick, arc and catch. Log catch success rate per distance.
4. **Whiteboard** – a pen on a tray and a board. Tests grip snapping and stroke quality at different speeds.
5. **Door and drawer wall** – a hinged door, a cabinet of drawers, a lever and a valve wheel. Tests constrained objects and detents.
6. **Armory** – a pistol, loose magazines and ammo on the bench. Tests the backpack stash and pull, wrist pockets, and the full reload loop.
7. **Target lane** – a short range with knock-down targets. Tests aiming without a crosshair and two-handed steadying.

**Station 8: Balloon archery** – a bow on a rack, a quiver zone over the shoulder, and balloons drifting across an open field 5 to 30 m out. Tests the nock-draw-release loop, draw-to-speed tuning and arrow flight. Log hit rate and average draw length.

**Teleport, everywhere** – not a station but the way you get between them. Add a raised platform, a ramp that is too steep, and a low overhang so the valid and invalid target rules get exercised.

**Station 9: Harpoon tower** – a tall shelf of platforms at 3, 6 and 10 m, with marked anchor plates and a few unmarked walls that reject the hook. Tests aiming, pull speed and comfort at each height.

Tuning hooks worth building in from the start:

- A wrist debug panel showing grab state, hand velocity and which socket zone a hand is in.
- Live sliders for catch radius, pull launch speed, flick threshold and hand joint stiffness.
- A replay recorder for controller poses, so a bad throw or a missed catch can be replayed and tuned offline.

The first milestone is stations 1 to 3: physical hands, grabbing and the gravity-glove pull. Those carry most of what makes Alyx feel like Alyx.

## Built so far

As of Dec 6, 2026, the first milestone runs on the Quest 1 at 72 fps. It is in rust-games under `games/vr-playground`: `vp_sim` holds the physics and every interaction, with headless tests, and `vp_quest` is the headset app on `pk_xr`. Stations 1 to 3 are built, plus two passthrough stations that are not in the list above, the whiteboard, teleport, the door and drawer wall, the armory, the target lane, balloon archery and the harpoon tower (below): every station of the plan.

Where the build differs from the plan:

- **The gloves lock on the grip, not the trigger.** Touch has no finger curl, so the grip is the only real "close the hand". Point, close the hand to lock, then flick the wrist or pull back. Keep the hand closed to catch. The trigger stays free to curl the index finger.
- **Props are held where you grabbed them**, except the whiteboard markers, which snap to an authored pencil grip (the first prop with one).
- **Throws use the controller's velocity** over the last 50 ms, plus spin, rather than the hand body's, which lags behind.
- **The hand points 60° below the controller's handle.** OpenXR's grip pose runs along the handle, which leans up from where the fist points; taken as is, the hands pointed far too high. The turn is in the plane of the palm (about the axis through it), not about the knuckles; the angle is a tuning number (`hand_pitch_deg`).
- **Physics hands are velocity-driven:** each step the hand body gets the velocity that reaches the controller. A ghost hand shows the controller while the real hand is held back. Past 0.4 m the hand jumps to the controller, unless that would put it inside the level.
- **Tuning without a rebuild:** every feel number (catch radius, pull time, flick threshold, grip thresholds and more) can be set in a `dev.txt` file on the headset. That stands in for the live sliders until there is a wrist panel.
- **Getting between stations:** you walk, teleport (below), or jump with X and B. The right stick snap-turns 30°, and clicking it puts you back at the station.

### Passthrough stations

The Quest 1 supports `XR_FB_passthrough`. Its runtime only offers it to an app whose manifest declares `com.oculus.feature.PASSTHROUGH`, and it refuses to launch an app whose supported devices include "quest3". The real room shows through the headset's cameras only where the picture is see-through, and the cameras run only while something see-through is in view. The game numbers these stations 4 and 5 for now, ahead of the whiteboard.

- **Passthrough window:** a framed window in a wall shows the real room. A lens on a stand shows it too, wherever you hold it.
- **Floating orb:** a circle on the floor 2 m across. Walk in and the virtual room fades away, leaving a glowing orb floating in your real room. Grab it, let go, and it drifts back to its spot.

### Teleport

Built 2026-12-06, as the plan's *Teleport locomotion* describes, with its test course: a platform 0.3 m high, a ramp leaning 40°, and a slab on posts 1.2 m up, in the open corner past the lens stand. Smooth locomotion is not built.

- **Aim:** push either stick forward and an arc leaves that hand (7 m/s, under gravity; about 5 m on level ground). It is blue where it may land and red where not, and a ring with an arrow marks the landing.
- **Valid landings:** the floor and platforms only (tables, shelves and walls are refused), no steeper than 30°, with room for a standing body: a capsule 0.2 m round from knee height (0.4 m) to 1.6 m, clear of the level. The knee height lets you land right beside the platform.
- **Facing:** the stick's way turns the arrow: pushed straight ahead you land facing along the arc; pushed right, a quarter turn right of that.
- **Arrival:** let go of the stick. The view blinks dark for 0.07 s, you are moved (your head over the landing, the tracking floor at its height, so you stand on the platform), and it fades back in over 0.12 s. Held props come along.
- The snap turn ignores the right stick while it is pushed forward, so aiming never turns you.

### Door and drawer wall

Built 2026-12-07, station 7 in the game: a long wall behind the hand bench's, with a door in a frame, a cabinet of three drawers against it, a lever and a valve wheel with a gauge.

- **Taken by the handle only:** the door's lever handles (both faces), the drawers' bar handles, the lever's knob, the valve's rim anywhere round.
- **Held, it follows the controller along its joint:** the door and the lever turn with the hand's angle about their hinges, the valve unwinds turn after turn, a drawer slides with the hand along its rail. The hand stays on the handle and the ghost shows where the controller is; pull it 0.4 m away and the hand lets go.
- **Let go, it keeps going** and slows by its own friction. Detents: the door latches when swung shut (pushing a latched door does nothing; only its handle opens it), a drawer let go within 4 cm of shut pulls itself closed, the lever snaps to whichever stop it is nearer (up lights the lamp over it), and the valve's ratchet clicks every 30° (a tick in the hand), filling the gauge over its three turns.
- The log notes the latch, the drawer closing, the lever's on and off, and the valve's quarter turns. **Y** puts it all back.

### Armory

Built 2026-12-07, station 8 in the game: a bench past the whiteboard's wall with a pistol, two magazines and two boxes of rounds; three spare magazines and 20 rounds start in the backpack.

- **Pistol:** snaps into a pistol grip (the barrel where the fist points) and stays there with the grip let go; squeeze the grip again to drop it (the bow and the harpoon the same). The trigger fires the chambered round: a ray from the muzzle, out to 80 m, that pushes what it hits; the next round comes up from the magazine, and after the last the slide locks back. Nothing chambered, the trigger only clicks.
- **Reload loop:** **A** (or **X** with the pistol in the left hand, which then doesn't step stations) drops the magazine. Bring a magazine's top to the foot of the grip and it seats itself; seated with the slide locked back, the slide runs home on a round. Close the other hand over the back of the slide (anywhere above the grip and behind the ejection port, within 13 cm of the slide's rear: the controllers bump before the hands would touch) and pull it back 4 cm to rack a round in. The hand ticks as it comes into reach of the slide, or of the backpack.
- **Backpack:** let go of a magazine or a box of rounds over your shoulder (behind your head) and its rounds go in; close a hand there (from beside your ears back, about eye level) and a magazine comes out loaded with up to 10 of them. The log says how many rounds are left.
- **Wrist pockets:** let go of a magazine or a box at the back of the other wrist and it rides there; take it again with the other hand.

### Harpoon tower

Built 2026-12-07, station 11 in the game: a 10 m column past the teleport course with platforms at 3 and 6 m on its face and a deck on top; each has an orange anchor plate (the top's on a post at its edge). Beside it stands a bare wall with no plate. The harpoon lies on a stand to your left.

- **Harpoon:** held like the pistol. While its hook is in the tube a thin line shows where a hook fired now would go, falling a little: green if it ends in an anchor plate, red if not.
- **Hook:** the trigger fires it at 40 m/s on a 25 m line. In a plate it holds; anywhere else (the column, the bare wall, a platform's edge) it glances off and reels back in, and the log says so. Let go of the harpoon and the hook comes home.
- **The pull:** a hook that holds pulls you up: out from the wall and over the platform's edge, then onto it, at 5 m/s on average, easing in and out (7.5 m/s at the most). The view dims by 30 % at the middle of the pull for comfort (`PULL_DIM`, `PULL_SPEED` in `play.rs`). The log gives each pull's length, time and speeds. Get down by teleporting (the platforms are floors) or the station's button.

### Balloon archery

Built 2026-12-07, station 10 in the game: a stand past the window wall facing +Z over a green field, the bow on a rack to the left, eight balloons drifting across 6 to 31 m out at different heights.

- **Quiver:** with the bow in one hand, close the other over your shoulder (behind your head) and an arrow comes out, pinched at its nock. Let go of an arrow there and it goes back. There are twelve; when none is left, the one shot longest ago comes back.
- **Nock, draw, loose:** bring the arrow's nock within 12 cm of the middle of the string and it clicks on; the pinching hand now holds the string. Draw back along the bow (up to 60 cm; the hand buzzes harder the further) and open the hand. The arrow leaves at a speed in proportion to the draw, 48 m/s at full draw; drawn less than 8 cm it just drops.
- **Flight:** arrows fly on their own ballistic paths (not the physics engine's), nose along the path, and stop at the first thing a ray from the tip meets: a balloon pops (the arrow flies on), anything fixed holds the arrow stuck in it, a loose thing is knocked.
- **Balloons** drift on set paths, bobbing; a popped one comes back three seconds later.
- **Logged:** each loose's draw and speed; each pop's distance; pops out of arrows by distance band (under 12 m, 12 to 22, past 22) and the last and average draw.

### Target lane

Built 2026-12-07, station 9 in the game: a counter beside the armory, facing four steel plates on stands at 2.5, 4 and 5.5 m, at different heights, before a backstop.

- **Knock-down plates:** a hit knocks a plate flat backward on its hinge; once all four have been down two seconds they come back up (**Y** too).
- **No crosshair:** you aim down the pistol. Each shot counts against the plate nearest the barrel's line (within about 11°), and a hit for the plate it struck; the log gives hits out of shots for each distance.
- **Two-handed steadying:** close the other hand on the pistol anywhere but the back of the slide and it steadies it: the pistol hand is smoothed toward its controller, which takes out most of the shake (in the tests, the barrel wanders less than 60 % as far). Open the hand to let go; the pistol stays in the other.

### Whiteboard

Built 2026-12-06, station 6 in the game (after the two passthrough stations). The board stands on its own wall past the prop table, with a tray of three markers (black, red, blue) and an eraser.

- **Grip snapping:** take a marker anywhere and it snaps into a pencil grip, its tip ahead of the fingers and tipped 25° down.
- **Strokes:** the tip on the board lays down ink, sampled every physics step (120 a second) and smoothed between samples, so a fast stroke stays a clean line. While a marker is held, the ink follows the controller rather than the physical tip, which pivots and slides when pressed into the board.
- **Stroke quality is logged:** each stroke's length, top speed and spacing between points, e.g. a 6 m/s stroke has points about 3 cm apart and still draws as one smooth line.
- **Eraser:** rub it on the board, felt side or not, and it removes the ink it covers. **Y** at the station wipes the board and puts the markers back.

### Story Minigames (Beacon Ridge & Relay Depot)

Stations 12–14 add two self-contained story minigames situated ±120 m from the hub along `X`, reached via hub portals (pedestal buttons or walking through either portal arch) or normal X/B station stepping:

- **Beacon Ridge (bow minigame, station 13):** An alpine dusk ridge with friendly keeper **Maren** (`CharacterId::Maren`, nonviolent, no colliders), a watchtower lever & drawer, braziers/torches, four signal beacons, flammable crates/kindling barriers (fire spreads within 1.0 m after 1.5 s and collapses burnt barriers), a rope-pulled gorge drawbridge, and a two-hand comfort line ridden down from the cliff to a landing field, where two landing beacons bring a supply glider down before a storm closes the pass (DECISIONS P28).
- **Relay Depot (pistol minigame, station 14):** A twilight industrial yard with maintenance robot **Tinker-7** (`CharacterId::Tinker7`, nonviolent, no colliders), padlocked supply/breaker lockers, destructible crates/bottles/barricades routed into a 40-slot recycled debris pool (5 s TTL), 3 waves of unmanned patrol drones firing dodgeable/shootable 3.5 m/s stun orbs against a 3-pip wrist shield (0 shield triggers a 3 s dimmed stun and restarts the active wave—never death), and a 3-weak-point heavy Carrier drone finale.

### Audio (`vp_audio`) & 3D Text Panels

- **Audio (`vp_audio`):** 48 kHz stereo output (`cpal` AAudio on Android, graceful null-sink fallback on headless desktop, excluded on wasm32) with lock-free SPSC event transport (`RingProducer`/`RingConsumer`), zero-allocation sample mixer, exhaustive procedural SFX for every `vp_sim::Event` with stereo pan + distance attenuation + Doppler drone hum + distinct character voice babbles, and pre-generated `crates/music` loops for Beacon Ridge and Relay Depot (`intro`, `playing`, `won` moods, −9 dB speech ducking, silent hub).
- **3D Text Panels:** Geometry-only quad-stroke ASCII text panels (`vp_quest::text`, `Look::Glow` unlit shader, ≥ 2.5 cm/m cap height) rendering character dialogue, live objective checklists, wave/shield status, scores, best scores, and hub portal instructions with no textures. None of them is on a line of sight from where a step is done to what it has the player look at: `vp_quest/tests/sightlines.rs` plays every step and computes it. The text that follows the player (a distant speaker's subtitle 1.8 m off, beside the gaze and below it; the wrist guide; the menu) is hidden with B or Y, and says so (DECISIONS P31).
