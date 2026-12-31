# Rover: decisions

Why the vehicle model and the game are the way they are, newest last. Each
entry: what was decided, why, and what it costs.

## R1. Physics: Rapier, Rover as a multibody, at 240 Hz (2026-12-05)

**Decided.** `rv_sim` is Rapier 0.36.1 (`enhanced-determinism`), the same
version and features Mech Works trains and plays on. Rover is a chassis with
four corners, each a chain in reduced coordinates:
`chassis -prismatic Y-> strut -revolute Y-> knuckle`, plus the wheel on an
impulse joint (R2). Each joint's implicit, force-based motor is the part it
models: the spring and damper (with preload) on the strut, the steering
servo on the knuckle, the motor's speed controller with its torque limit on
the axle. The tires are real contact (round cylinders on the ground), not
ray casts. Fixed step (240 Hz), fixed solver iterations (4), the
stabilization pass off.

**Why.**

- *One codebase for the VR game and the RL environment*: Rapier runs with no
  renderer, on one core, deterministic bit for bit (a test checks it), and
  in wasm the same as natively. Bevy's own physics plugins would tie the sim
  to the engine.
- *Rock crawling is the point*: a ray-cast vehicle (one ray per wheel, a
  tire formula) feels good on roads and badly on ledges and rocks, where the
  tire's side and front touch. Real wheel colliders climb a ledge of half
  their radius and rest on rocks where they touch them.
- *Implicit joint motors* stay stable at spring rates and servo stiffness
  where explicit forces would need a smaller step; a multibody's joints do
  not stretch under a 38 kg chassis the way impulse joints do.
- *Fast enough*: about 13 000 steps/s on one core (54x real time) with the
  placeholder; parallel environments multiply it.

**Costs.** Rapier's tire friction is Coulomb, without a slip curve: the feel
is tuned with friction, the speed controller's gain and ramp, and the
motor's inertia (`armature`). 240 Hz is four physics steps a frame at 60 fps;
a policy steps at a multiple (`Sim::step_n`).

## R2. The wheels are rigid bodies, not multibody links (2026-12-05)

**Decided.** The wheel alone is a plain rigid body on an impulse joint
(revolute, the drive motor) to its knuckle; the rest of the corner stays in
the multibody. Each wheel carries the motor and gearbox's inertia as felt at
the wheel (`drive.armature`, 0.05 kg m^2).

**Why.** Rapier solves a rigid body's contact friction as one coupled 2x2
problem, but a multibody link's as two separate world-axis directions. On a
wheel, light to spin and heavy to push sideways, that made the grip depend on
which way the rover faced: a skid-steer turn ran 8x faster heading 45 degrees
than heading north. With the wheel a rigid body the turn rate is the same
whatever the heading (`tests/vehicle.rs`,
`skid_turns_at_the_same_rate_whichever_way_it_faces`). The armature keeps the
wheel's spin inertia within reach of the rover's, which the solver also
needs; a real geared motor has that much anyway.

**Costs.** An impulse joint can stretch a little under a hard hit; at 240 Hz
with these masses it has not been visible.

## R3. The headset client draws for itself, on the kit's OpenXR shell (2026-12-06)

**Decided.** VR is a third crate, `rv_quest`: `rv_sim` stepped as the
desktop client steps it, drawn by a small GLES 3 renderer (both eyes in one
multiview pass, 4x MSAA) on `pk_xr`, a new kit crate lifted from Midnight
Playground's Quest client (the kit's D11). The scene is the pad's own
colliders, Rover's parts from `RoverPose`, a sky, and Rover's shadow worked
out in the fragment shader as a soft footprint cast along the sun (no shadow
maps). Two ways to be there: standing on the pad beside Rover at 1:1, as
with the real robot and its remote, and riding on its mast.

**Why.**

- *The headset is a Quest 1*: Bevy's renderer wants about a hundred times
  its GPU (Midnight Playground's D1258 measured it). A scene this small could
  maybe be forced through Bevy on a Quest 2 or 3, but not the owner's
  headset, and not at 72 Hz with room to grow into milestone 2's workshop.
- *The same simulation*: `rv_sim` is untouched and needs no engine, so a
  second client costs only its drawing and controls.
- *Comfort first in the ride*: the head is put at the mast with the way it
  faced in the room as Rover's forward, and the horizon stays level unless
  tilt is asked for; the seat's height is smoothed over 60 ms. Pitch and
  roll you don't make yourself are what make people sick, and a crawler on
  rocks pitches and rolls all the time. Snap turns, not smooth ones.
- *Standing is the default*: it is how the owner drives the real Rover,
  and it is the comfortable view.

**Costs.** Two renderers draw Rover: a change to its look goes in `rv_game`
and `rv_quest` both. The shadow is a footprint, not a shadow map: it lies on
whatever is under Rover, flat. No HUD or sound in the headset yet. Not tried
on a headset by this session (none was connected): the pictures from
`rover-quest-shot` and the multiview programs compiled on the desktop are
what was checked.

## R4. Two levels, and the workshop as one list of parts (2026-12-29)

**Decided.** A `Sim` is in a `Level`: the test pad (`Sim::new`, unchanged, bit
for bit) or the workshop (`Sim::in_level`). The workshop is a list of simple
solids with paints (`rv_sim::workshop::parts`), built in code; every solid one
is a collider, and both clients draw the one mesh made of all of them. The
roll-up door is a kinematic body moved inside `Sim::step`, part of the state's
hash, and goes back up by itself rather than close on Rover.

**Why.** The owner tuned the feel on the pad and trains on it: nothing about
the workshop may move it. One list keeps the picture and the physics the same
without an asset pipeline, diffs as text, and costs little to step: about 1300
colliders slow a step by some 5 %, since only those near Rover are looked at.

**Costs.** Detail is what boxes, rounds and hulls can say. A modelled prop
(Acorn, Rover's own STEP mesh) will need a mesh part beside them.

## R5. The workshop's lamps are baked at the mesh's corners (2026-12-29)

**Decided.** `examples/bake` traces, for every corner of the mesh, the lamps
(with shadows), the sky it sees with the door shut and open, the sun, and one
bounce; six bytes a corner in `light.bin`, built in. A grid of probes at
Rover's height lights Rover by the same numbers. The headset uses all of it;
the desktop takes the sun's shadows from Bevy instead.

**Why.** Fourteen lamps with shadows are out of a Quest 1's reach live, and
this look (dim shop, warm lounge) is the milestone. Baked, they cost a few
vertex attributes. Tracing in the headset at start would take many seconds.

**Costs.** The file must be made again when the level changes (a test says
so). Shadows are as fine as the mesh's corners, 25 to 50 cm on floors and
walls. Nothing that moves casts a lamp's shadow, and rain or night will want
bakes of their own (milestone 4).

## R6. The workshop stands on a ridge in a foggy redwood forest (2026-12-29)

**The owner's direction, for milestone 3.** The place is Skyline Boulevard
(CA 35) in the Santa Cruz Mountains, near 37.405 N, 122.301 W, not to be
copied exactly: the highway runs along the ridge behind the workshop and a
little above it, and in front the hillside falls away under damp, foggy
second-growth redwoods. No fence round the yard; the gravel is a rounded
pad in front of the building and down its sides, and the forest starts at
its edge. "It should capture the feeling of being in the forest." The
owner's own fisheye footage of such a slope was the reference for the look:
many straight, thin trunks close together with a few big ones, a floor of
grey-tan litter with little undergrowth, fallen logs, sword ferns, the sky
bright only through high gaps.

**Decided.**
- *One height field for all the ground* (`workshop::land`, 1 m cells, 152 m
  by 172 m): the bench the building and pad stand on, the hillside (15 to
  35 % down from the pad), the driveway up to the highway, the dirt road and
  the trail graded into it. Its corners carry paints; a cell takes the look
  most of its corners have. Rover's world ends at walls nobody sees, inside
  the field's edges and at the highway's gate; past them the same slopes go
  on as a coarse picture.
- *The highway is scenery*: level asphalt along the ridge behind a wire
  fence and a shut gate at the top of the driveway.
- *Trees are a foot to hit and a picture above*: about 2,350 of them (1,150
  on the map), placed by a hash of their cell so they never move. Only the
  first 2.4 m of a trunk (3.4 m of an old one's flared foot) is a collider.
  Crowns are whorls of drooping two-sided triangles with a spire above: the
  sky shows between them from below, as it does in the footage.
- *Trees and ferns are not baked* (290,000 triangles): each corner takes the
  light of the air it stands in (a coarse grid of probes over the whole
  field, added to `light.bin`) and its height up the tree. The ground is
  baked as before, with the crowns as shade that lets 42 % through.
- *Fog does the forest's work and the headset's.* What is `d` m off shows
  through by exp(-(d/52)^2): clear across the pad, grey by 60 m, gone by
  105 m, where the headset stops drawing. Past 48 m the headset draws a tree
  as a pole and a cone. The fog's sky is the main light; the sun is a pale
  warmth.
- *The road and the trail have the forest floor's look*, paler: a look
  changes by the cell, and two looks would show the cells along a curve.

**Costs.** The headset draws 45,000 to 130,000 triangles a view (most from
inside the shop looking out), on a renderer not yet tried on a headset. The
bake takes a minute on three cores, not five seconds. Stepping is about a
fifth slower in the forest than on the pad (31x real time against 41x, on a
loaded machine). The fog is always on: milestone 4's weather has it to
vary. Crowns far off are cones, and the change at 48 m can be seen by
looking for it.

## R7. The speed controller holds Rover where it stops (2026-12-29)

**Decided.** With no throttle and a side's wheels slower than
`drive.hold_speed`, the controller adds torque for how far that side has
crept since (`drive.hold_gain`, N·m/rad, within the torque limit): the
integral term a real velocity-mode controller has. It lets go the moment a
speed is asked for.

**Why.** The first slopes showed it: a speed loop alone needs an error to
make a torque, so Rover parked on the trail (20 % down) rolled away at 3 cm
a second. On the flat nothing changes: top speed, the stop from it
(0.44 m), the turns and the ledges measure the same.

**Why by the side, not the wheel.** As the suspension settles, front and
rear wheels turn a little against each other; held one by one they stay
wound up against the ground.

**Costs.** Two more numbers in `rover.toml` (a config from before must add
them). The same actions give different bits than before milestone 3, on the
pad too.

## R8. What is drawn moves evenly: the frame loop, the clock and the camera's boom (2026-12-30)

The owner found the forest build's camera "extremely glitchy", driving
and panning both, and a slight jumpiness in Rover itself. Three causes,
found by measuring what the web build draws frame by frame
(`tools/motion.mjs`, the kit's `js/motion.mjs`).

- **The frame loop blended the wrong poses** (since milestone 1, in both
  clients). It kept the pose from before the frame's first step and
  blended to the latest by the fraction of one step; at 240 Hz a frame
  is four steps, so Rover was drawn anywhere from a frame ago to now.
  The loop is the kit's `pk_lockstep::pacing::Tween` now
  (`Driver::between`, `Play::between`), which keeps two poses one step
  apart. A pause leaves Rover where it was drawn, where it used to snap
  to the latest pose. Each client has a test that drives the real loop
  over ragged frame times at the displays' rates and holds the drawn
  motion within 5 % of steady; the old loop fails it at 85 %.
- **The game's frame time was not the display's** (every web game's; the
  kit's D17). `pk_shell`'s display clock mends it.
- **The camera's boom came in at once** when something solid crossed the
  line behind Rover: a third of a metre in one frame as the view turned
  past a big tree or a door post. It comes in at 14 a second now (most
  of the way in 0.1 s) and still goes out at 3. For that tenth of a
  second the eye can be inside the thing, which is seen through.

**Measured** in headless Chrome at 60 Hz (WebGPU; the mean frame's
distance from steady motion, and the worst, by the display's clock):
Rover driving the forest road from 20.9 % and 99 % to 0.3 % and 1 %;
the eye from 5.5 % and 70 % to 0.2 % and 1 %; the eye with the view
panned at rest from 3.7 % and 58 % to 0.1 % and 0 %. The eye's largest
jump panning in the grove from 0.39 m to under 0.1 m.

**Looked at and left.** A mouse drag: each of 346 moves turned the view
by the same 1.63 degrees, none doubled or dropped. The ride view's pitch
while driving: it follows the ground (its changes keep their sign for
many frames), not a chatter. The door is drawn at the latest step, not
between two: it moves 3 mm a step.

**Not known.** How it feels on the owner's screen: the measure is a
headless Chrome on this machine, where no frame was late. The desktop
client draws the whole forest every frame, and a device that cannot
keep the display's rate will drop frames, which the display's clock
makes even in time but not smooth. The headset client's loop is mended
and tested the same way, but it has not run on a headset.

