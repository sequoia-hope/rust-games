# Decisions

**P1. Native on `pk_xr`, not Bevy or WebXR (2026-12-06).** A Quest 1's
Adreno 540 holds 72 fps with a small multiview GLES renderer (about 1 ms of
CPU a frame here) and not with Bevy; the Quest Browser's WebXR adds its own
cost. Same path as Rover's and Midnight Playground's headset clients. The
renderer is Rover's, adapted (premultiplied alpha for passthrough, a fade).

**P2. Velocity-driven physics hands.** Each step a hand's dynamic body gets
the velocity that reaches the controller in one step (clamped), so walls
and benches stop it and it pushes props with its real speed. Held back past
`hand_snap` it jumps to the controller, unless that would put it inside
the level.

**P3. Grab where touched.** A grab joins the prop to the hand where they
are (a fixed joint, contacts off), with no snapping to a grip pose: every
prop holds as it was picked up. Throws use the controller's velocity over
the last `throw_window` seconds (plus spin × lever arm), not the hand
body's, which lags.

**P4. The gloves lock on the grip, not the trigger** (the plan said
trigger). Touch has no finger curl, so the grip is the one "close the hand"
there is; the flick then closes the loop the same hand started, and the
trigger stays free for the index finger.

**P5. Passthrough layer under the eyes.** `XR_FB_passthrough`'s
reconstruction layer goes under the eyes' layer, which blends by its
alpha: the renderer writes premultiplied colour and a hole writes zero. The
cameras run only while something clear is in sight (the window near and
ahead, the lens held, the orb's circle). On the Quest 1 the runtime offers
the extension only with `com.oculus.feature.PASSTHROUGH` in the manifest,
and aborts an app whose `supportedDevices` names a device it doesn't know
("quest3"): the manifest says `quest|quest2`.

**P6. The hand points 60° below the controller's handle (2026-12-06).**
OpenXR's grip pose runs along the controller's handle, and a Touch
handle leans up and forward from where the fist points. Taken as the
fingers' direction it made the hands point far too high (the owner,
first try in the headset). The hand frame is the grip pose rolled palm
down and pitched down `hand_pitch_deg` (60 by default; `dev.txt` sets it).
The turn is about the grip's own X, through the palm, since the handle
leans from the fist in the plane of the palm; then the roll. (First built
the other way round, the turn was about the knuckles' line and swung the
hand sideways: the owner's second report, 2026-12-07.)

**P7. Ink follows the controller, not the marker's tip (2026-12-06).** A
held marker is a physical body, so a tip pressed into the slick board
pivots and slides, and at speed it bounces off: inked where the tip was,
strokes got hooks at their ends and broke into pieces. While a held
marker touches the board (or the controller puts its tip at or past the
face), the ink goes where the controller puts the tip. The marker still
stops at the board, so it feels solid. The markers are the first prop
with an authored grip (`PropKind::grip`): a pencil grip, the tip 4 cm past
the fingertips so the tip, not the fingers, meets the board.

**P8. Teleport lands by the level's surfaces, checked without the broad
phase (2026-12-06).** A landing is good on `Surface::walkable` pieces
(the floor and platforms; the colliders carry it in `user_data`), no
steeper than 30°, with a standing capsule from knee height (0.4 m) to
1.6 m clear of the fixed pieces: from the knee, so a ledge beside you
(the platform from the floor) doesn't refuse it. The arc and the capsule
are tested against each fixed collider in turn rather than through
rapier's query pipeline, which sees nothing before the first step; the
level is a few dozen boxes. The move happens at the darkest point of a
0.07 s blink, and the tracking floor goes to the landing's height.

**P9. Fixtures follow the controller along their joints (2026-12-07).**
A door, a drawer, a lever and a valve are props on a rapier joint to the
room, but a hand holding one is not jointed to it: each step the fixture
is given the velocity that takes it to where the controller asks along
its joint (its angle about a hinge, unwound for the valve's turns; its
distance along a rail), and the hand is driven to its place on the
handle. A hand jointed to a fixture fought the joint, and the fixture's
weight dragged the hand; this way a heavy door moves exactly with the
hand, and letting go keeps its speed. Detents, latches and friction are
the same steering when no hand holds it. Hands still push fixtures
(the hand collides with them when not holding), but a latched door holds.

**P10. New props are built from parts (2026-12-07).** `model::Model` lists
a prop's boxes, cylinders and balls once; the collider and the mesh are
both made from that list, with the handle zones and the joint beside
it. Every station from 7 on adds models rather than collider and mesh
code of its own.

**P11. The backpack holds rounds, not things (2026-12-07).** What goes in
over the shoulder is counted as rounds; what comes out is a magazine
loaded from them. Magazines that go in become spares, out of the world,
for the next pull; three start there. A pistol's grip depends on the
hand (`Model::grip(h)`): its top is on the thumb's side, which is -X in
the right hand's frame and +X in the left's. The pistol hand's lower
face button drops the magazine; on the left that is X, which otherwise
steps stations, so X steps only while the left hand holds no pistol.

**P12. Arrows fly on their own paths (2026-12-07).** A loosed arrow is a
kinematic body the simulation moves itself, each step a ballistic step
with a ray cast from its tip along it: at 48 m/s an arrow covers 0.53 m
a step, more than a balloon is wide, so a physics body would tunnel
through what it should hit, and the arrow should turn along its path
anyway. The balloons, too, follow set paths (kinematic), so they drift
the same way every time and an aimed test can lead them. The quiver is
the backpack's place over the shoulder: with a bow in the other hand, a
hand closed there takes an arrow instead of a magazine.

**P13. The simulation hooks, the game pulls (2026-12-07).** The hook's
flight and whether it holds are the simulation's (`Event::Hooked`), but
moving the player is the rig's, so the pull is `Play`'s: it carries the
rig along a two-leg path (out from the wall below the plate and over the
platform's edge, then onto it) eased in and out, and lets the hook go on
arrival. Straight to the platform would carry you through its edge. The
view dims a little at the middle of the pull rather than blinking: a
pull lasts a second or two, and you should see it happen. The aim
preview runs the hook's own flight steps, so green means it will hold.

**P14. What you use stays in hand (2026-12-07).** After the first
test on the headset the owner asked for the pistol, the bow and the
harpoon to stay in hand: holding the grip the whole time while working
a trigger or a string is tiring. These three (`Model::sticky`) stay held with the
grip let go, and the next squeeze drops them; the hand is drawn closed
on them. Everything else is still held only while the grip is. The
pistol also starts loaded, so the first trigger pull fires, and the
zones a hand reaches into blind (the slide's rear, the backpack and
quiver over the shoulder, the string's nock point) are larger than the
hands alone would need: two Touch controllers bump at about 10 cm
apart, and a reach over the shoulder ends beside the ear, not behind
it. An empty hand ticks as it comes into the slide's or the backpack's
reach.
