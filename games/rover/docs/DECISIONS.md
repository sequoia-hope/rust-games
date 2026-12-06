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
