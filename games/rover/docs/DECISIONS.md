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
