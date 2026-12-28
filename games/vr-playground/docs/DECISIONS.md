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
pistol still starts empty: the owner is happy loading it first. The
zones a hand reaches into blind (the slide's rear, the backpack and
quiver over the shoulder, the string's nock point) are larger than the
hands alone would need: two Touch controllers bump at about 10 cm
apart, and a reach over the shoulder ends beside the ear, not behind
it. An empty hand ticks as it comes into the slide's or the backpack's
reach.

**P15. Lock-free procedural audio & pre-rendered music (2026-12-07).**
`vp_audio` runs a 48 kHz stereo `cpal` stream (AAudio on Android, preferring
48 kHz stereo F32 then I16 and matching the device's hardware sample rate on
fallback; graceful null sink on headless desktop; excluded on `wasm32`) fed over
a lock-free raw-pointer SPSC ring buffer (`RingProducer` / `RingConsumer`).
The real-time mixer allocates zero heap memory and acquires zero locks per
sample, mapping every `vp_sim::Event` exhaustively to synthesized SFX with
stereo pan, distance attenuation, continuous loops (fire, drone hum with
Doppler, wind), and distinct pitched babbles per character. All 6 minigame tracks
(`acoustic`/`orchestral` for Beacon Ridge; `synthwave`/`outrun`/`uplifting` for
Relay Depot, across `intro`, `playing`, `won` moods) are pre-rendered off-thread
into seamless 12 s stereo `i16` PCM loops at startup so real-time music playback
never calls into `crates/music`, crossfades clicklessly per slot, ducks −9 dB
when dialogue is active, and keeps the hub silent.

**P16. Geometry-only 3D text panels (2026-12-07).** Rather than adding a
texture sampler and glyph atlas to the Quest 1 multiview shader, dialogue,
objectives, wave/shield/score boards, and portal signs emit batched world-space
quad-stroke geometry (`vp_quest::text`, `Look::Glow`, ASCII 32–126) with
cap height ≥ 2.5 cm per metre of reading distance.

**P17. Distant areas and distance culling for Quest 1 budget (2026-12-07).**
Beacon Ridge (`BOW_ORIGIN = +120 m`) and Relay Depot (`GUN_ORIGIN = -120 m`)
are offset ±120 m from the hub along X so each area can batch its static
architecture and terrain into one mesh (`Shape::BowStatics`, `Shape::GunStatics`)
and distance-cull parts outside 85 m, keeping rendered frames well under
the Quest 1 budget (≤ 150 draw calls, ≤ 120k triangles, ≤ 2.5 ms desktop
sim step). Players move between the hub and both areas via hub portals
(pedestal button or stepping through the archway) or X/B station stepping.

**P18. Strictly nonviolent story characters (2026-12-07).** Maren and
Tinker-7 have purely visual transforms (`CharacterTracker`) and zero physics
colliders, so bullet rays, arrow flights, fire ignition, and rope
attachments never interact with them (`R1`). Targets are strictly physical
mechanisms, breakable props, and unmanned drones (`R2`).

**P19. Rope arrows via rack and bow-hand face button (2026-12-07).** Players
can take physical rope arrows stocked on the watchtower bench rack or draw
one directly from the shoulder quiver whenever the bow hand's lower face
button (`X`/`A`) is held while pinching over the shoulder. Loosed rope
arrows trail a rope and anchor into `Surface::RopeHold` woodwork to pull
jointed mechanisms (drawbridge hand-over-hand) or span a two-anchor
zipline.

**P20. Ziplines reuse the eased comfort pull (2026-12-07).** Grabbing a
rigged zipline launch zone near `start_post` with both hands keeps a held sticky
bow and emits `Event::ZiplineStart`, reusing `Play`'s eased, level-horizon pull
path with 30% view dimming (`PULL_DIM = 0.30`, P13/R4) and landing 1.0 m past the
summit post onto the clear summit deck instead of adding raw physics locomotion
or camera tilt.

**P21. Padlocked fixtures and recycled 40-slot debris pool (2026-12-07).**
Padlocks lock hinged doors closed until shot off with a bullet; shattering
bottles, crates, glass panes, and barricades activates fragments from a
pre-allocated 40-slot `DestructiblePool` with a 5 s lifetime instead of
calling `self.props.remove`, keeping `PropId` indices stable across
long sessions.

**P22. Analytic unmanned drones and non-lethal shield reset (2026-12-07).**
Patrol drones and the 3-weak-point heavy Carrier follow deterministic
analytic hover/bobbing paths (`DroneTracker`), telegraph shots visually
and audibly for 1.0 s, and fire visible 3.5 m/s shootable stun orbs against
the player's 3-pip wrist shield. Depleting the shield dims the view for
a 3 s recovery stun and restarts the current drone wave with full shield
and supplies (`R2`/`R4`).

**P23. Minigames are started, followed and left in the world, not with
buttons (2026-12-07).** The owner, after playing Beacon Ridge: they could
not recall Maren's instructions or get them back, did not know which button
left the game, and do not remember which button is which; they asked to
start by picking up the bow and to leave through a door behind them. So:
picking up the area's weapon starts its game (the Start button still
works); a "back to hub" door with a sign stands 2.4 m behind each start
(`area::EXIT_PORTALS`, walked through like the hub's portals); the next
step, from the first objective not done (`Sim::guide`), floats over the back
of a wrist when it is turned toward the eyes and looked at (`GUIDE_FACING`,
`GUIDE_GAZE`), and the character's dialogue panel shows it when they are
silent; touching the character with an empty hand has them say it again.
Inside a game X no longer steps stations and Y repeats the step instead of
resetting the whole run.

**P24. One menu button for the system; the face buttons are the game's
(2026-12-08).** The owner's playtest: the face button on the arrow hand
(B) threw them out of Beacon Ridge, a stray press switched minigames while
holding the pistol, the wrist guide popped up over the hand reaching for
the pistol and over the left hand when they looked at it, and Maren's
lines were unreadable from 5 m. So: X, B, Y and the right stick's click no
longer step stations or reset anything; the left **menu button** opens a
small panel (`vp_quest::hud`) 0.8 m ahead at chest height, its items
picked by pointing a hand and pulling the trigger, which the simulation
does not see while the menu is open (a pick never fires the bow or the
gun). The wrist guide now wants an empty hand raised within 0.5 m of the
eyes and no lower than 0.6 m below them, not within 0.25 m of a prop, held
for 0.4 s (`hud::WRIST_DWELL`), and sits beside the wrist, out to that
hand's side of the view, never over the fingers. A speaker more than 4.2 m
away is subtitled 1.2 m ahead and 20° below the eye line; the subtitle
follows the gaze only once it is 25° off. The rope-arrow steps light the
button under the bow hand's thumb (`Sim::button_hint`), and the guide says
where the button is ("under your bow-hand thumb") rather than its name.

**P25. Beacon Ridge's targets are marked and its tools obey the body
(2026-12-08).** From the owner's second playtest:
- *The drawbridge.* Pulling its rope toward you pushed it away and down. It
  was spawned unturned, so its hinge sat on the player's side and its free
  end stood over the chasm; the pull lowers it, so it fell away. It is now
  turned half round: hinged on the mid-ridge edge, raised there leaning
  toward you, and pulled down toward you.
- *What to shoot.* The next step's target (`Sim::objective_marker`) has a
  soft beam over it and a chevron bobbing above it; beacons have glowing
  coals. Maren stood in line with the first beacon from the start, so you
  shot past her: she now stands to the left of it.
- *The second beacon* could be walked up to: it now stands on a 3 m rock
  pillar and has to be shot. Fire pits by the drawbridge's landing and on
  the summit (always lit) light arrows there; the old way, lighting at a
  beacon and carrying the arrow up, could not survive the ride.
- *The "zipline" went uphill.* It is called a lift line and sounds like a
  winch's ratchet; it rides up from the low post, and a fresh two-hand grip
  at the top rides it back down (a grip still closed on arrival does not).
- *The bow fell when its hand took the line.* A bow hand closing on a rigged
  line now puts the bow on the back; it comes back to that hand when the
  ride ends, or when the hand lets go without riding.
- *Maren was left behind.* She goes ahead to the part of the ridge you are
  on (watchtower, mid-ridge, summit) and says the next step there; her
  panel turns to you.
- *Fire spread* to kindling and the barricade is kept: it is flavour, and
  nothing an objective needs (bow, arrows, bridge, posts) can burn.

**P26. A forgiving pistol, and no silent hits (2026-12-08).** The owner's
playtest of Relay Depot: racking was unreliable with no hint what to do,
a magazine taken the wrong way round would not go in, an ejected one stuck
between hand and gun, the support hand shoved the pistol, a stray press
threw it, it could not change hands or be put down at the hip, there was
no ammo count, Tinker-7 babbled the whole level, and shooting most things
(the glider, balloons with the pistol) did nothing. So:
- the slide racks from anywhere near its rear half, any side, on a 2.2 cm
  pull (`rack_reach`, `rack_pull`), also for a hand already closed as it
  arrives; it glows while it wants racking; both hands buzz;
- a magazine snaps upright in the fist (`Model::grip`), seats within 9 cm
  at any roughly upright angle (`seat_reach`, `seat_align`), and ejects
  down and clear, passing hands and props for 0.6 s;
- a held thing never collides with the hands (`held_pass_hands`);
- a sticky thing (pistol, bow, harpoon) goes on a squeeze held 0.4 s
  (`release_hold`), so a brief squeeze or a carried-over one never drops
  it; the face button never does;
- the other hand taking the pistol by the barrel (ahead of the rack zone,
  above the frame) is a hand-over; elsewhere it still steadies;
- let go within 20 cm of a hip (`holster_reach`), the pistol rides in a
  holster on the body, whose yaw follows the head slowly
  (`Sim::holster_pose`, `body_yaw`); the holsters reuse the wrist
  pockets' riding (`Prop::pocket` 2 and 3);
- a rounds bar across the back of a held pistol's slide and along both
  sides of its frame;
- each dialogue line babbles at most 1.6 s as it begins, then is quiet;
- every weapon's every hit goes through `Sim::impact` (an `Event::Impact`
  with its sound, sparks drawn for 0.35 s, a knock for loose things);
  balloons pop to any weapon, bullets mark the whiteboard; `tests/hits.rs`
  fires every weapon at one of every kind of thing and fails on a silent
  pair;
- the supply glider flies nose first (`scene::glider_pose`; since P28 `Sim::glider_pose`).

**P27. The characters' lines are one script, recorded (2026-12-08).** The
owner wanted real voiced lines, made as Midnight Playground's radio and
Snowboarding's announcers are, and more depth in each character. So every
spoken line is a row of `vp_sim::lines` (a macro makes each a `const` and
lists them all, so nothing can be said that the table does not hold); a
`DialogueLine` is only made from one (`DialogueLine::of`) and carries its
id, which names its clip. The guide's steps are script lines too, so what
the wrist shows is what the character says. Moods (Maren: warm, urgent,
proud, wry; Tinker-7: chipper, anxious, proud, apologetic) pick which
reference clip of the same voice a line is cloned from, so delivery varies
without the voice drifting. The lines were rewritten around a story: Maren
has kept the beacons thirty years, her knee has gone tonight, and a glider
carrying medicine for the village circles in a closing storm; Tinker-7's
drones are its coworkers, switched off and never harmed. Lines for beats
Beacon Ridge's rework will add (the storm's three warnings, the glider
turning back, the landing field's beacons) were recorded with the rest, and
are spoken since P28.

Clips are IMA ADPCM WAV (a quarter of 16-bit PCM, about 12 kB/s, decoded by
a few lines of our own, bit-exact with ffmpeg) held as 16-bit samples once
loaded. They are decoded at startup on a low-priority thread into a
write-once `ClipBank` (one slot per line), which the mixer reads lock-free
and never frees: the bank outlives the stream, like the music's
`TrackBank`. `index.json` records the words each clip was made from; a clip
made from older words is not loaded, so an edited line babbles until it is
recorded again rather than saying the wrong thing. A line plays from its
speaker's position, panned like other sounds but falling off more gently (a
floor of 0.45), and ducks the music while it plays.

**P28. Beacon Ridge has a purpose: bring the glider down before the storm
(2026-12-08).** The owner could not tell what the level was for, and riding
a line *up* to the summit made no sense. Now the story is the goal, and it
is in view from the start: a storm is coming down the pass (a dark front
creeping closer, the sky going over, snow thickening, the wind rising), a
supply glider with the valley's medicine circles blind overhead (seen, and
heard: its own drone loop), and down past the cliff lies a landing field
whose windsock mast shows over the edge. Maren's knee is gone, so the
player lights the way: the watchtower beacon, the drawbridge, the pillar
beacon, then from the cliff a rope arrow *down* to the post on the field,
7 m below, and the ride down the line; there both landing beacons beside
the strip (`beacon3` is both; Maren cheers the first). The glider then
descends onto the strip over 9 s and rolls out over 4 (`Sim::glider_pose`,
a curve from where it was circling), the strip's lamps are lit, the
village's windows come on in the valley as it stops, and the storm draws
back. The summit, its deck, beacon and post are gone.

- **The clock.** `Tuning::storm_secs` (360 s) from the start of a run;
  Maren hears the glider at 20 s and warns at 40, 70 and 90 % (each with
  the current step), the objectives panel shows a storm bar and the time
  left, and a run's score gains a point for each second left. Out of time,
  the run is `MinigameState::Lost` (`Event::MinigameLost`): the glider
  turns back, Maren says so and that Restart is in the menu, and the
  guide's step says the same. So every line P27 recorded for this rework
  is now spoken, and `NOT_YET_SPOKEN` is gone.
- **The line runs one way** (`Sim::register_one_way_zipline`): only from
  its start post down to its end; a grip at the bottom does nothing. The
  client's ride lands on the floor found under the far post (a drop of
  the teleport arc there), no longer clamped to y ≥ 0, and sags on the way
  down. The field has its own door back to the hub (`area::FIELD_EXIT`,
  the ridge's exit sign again); a door is entered only within 3 m of its
  height, so the field's door cannot be walked into from the cliff above.
- **Crossings are earned.** A teleport onto a later part of the ridge is
  refused (`Refusal::NotYet`) until its crossing is made: the mid-ridge
  until the drawbridge is down, the field until the line has been ridden.
  Going back is always allowed. The gorge before the field is 13 m wide
  and 11 m deep, past any arc anyway, and its floor is not a floor. This
  replaces F3's old check that an arc could cross the chasm before the
  bridge (it is now refused, and the playthrough checks both refusals).
- **Arrows and arcs reach lower.** An arrow is dropped 15 m below where it
  was loosed (it was y < −5) and the teleport arc 14 m below its start (it
  was y < −2), so both reach the field.
- **Budget.** The story's look is cheap: the snow is two static meshes of
  crossed flakes that follow the head and fall by translation (one draw
  each, only as the storm thickens), the storm front one translucent
  curtain, the strip's lamps and the village's lights one glowing mesh
  each whose colour turns them on, the windsock mast and the village's
  houses in the ridge's merged statics. The heaviest ridge view measured
  103 draw calls and 54,877 triangles (E2: ≤ 150, ≤ 120,000).

**P29. A level of its own: the simulation serves a second game
(2026-12-08).** Holodeck (`games/holodeck`) is built on this game's
crates, so that the hands, the bow and the rope arrow are tuned once, here
(its DECISIONS, H1). What that took is all additions; `Sim::new` and
everything the stations do are as they were:

- **`room::Level`** (pieces, props, buttons) and **`Sim::with_level`**:
  the same simulation over another level. `Level::playground()` is what
  `Sim::new` builds. In a level of its own (`Sim::is_playground()` false)
  the playground's own things stay off: the minigames and their areas,
  the portals, the whiteboard's marks, the stations' special resets, the
  balloons' paths and their coming back (there a balloon bobs where it was
  put, and a popped one stays popped).
- **For a game that makes and unmakes things**: `put_back`, `show_prop`,
  `vanish`, `fix_prop`/`move_fixed` (a prop taken out of the physics and
  moved by the game), `set_prop_velocity` (a current), `roped`.
- **The client's parts**: `scene::sim_parts` (the props, the hands and
  their shadows without the room), `draw::Scene::for_level` (another
  level's statics with the same props and hands; the playground's rooms
  and weather empty), `scene::line` and `scene::wrist_candidate` public,
  `play::event_sfx` (the simulation's events as sounds), and the **`app`
  feature** (default on) round `android_main`, so that a second APK can
  link this crate as a library.
- **Three changes of behaviour, for both games**, each found by playing
  Holodeck's river with scripted hands: a bow hand closing on the end of
  a rope to haul slings the bow, as it does on a rigged line (P25); a
  free hand closing where a rope's end hangs takes the rope, not the
  thing in the other hand (the end hangs by the bow that loosed it, and
  the hand took the bow); a second rope arrow into a prop or the
  drawbridge replaces the first line instead of holding the thing between
  two.

If a third game wants the hands, the interaction core should move to
`crates/` as a library with a changelog; with two, the two games' tests
are the contract.

## P30. Wind, rain and motes in the world shader; a hand that snaps keeps its bow (2026-12-08)

For Holodeck's river, usable by any level here:

- **`Look::Leaf`**: lit as `Plain`, moved in the vertex shader by the
  wind. How far a vertex goes is its normal's length beyond 1, so a mesh
  says which parts are stiff and which are loose with no new vertex
  attribute (the fragment shader normalises it).
- **`Look::Rain`, `Look::Mote`**: a particle is a quad whose vertices all
  carry its middle as their position and their own corner's offset as the
  normal; the vertex shader makes it fall or wander and wraps it into a
  box round the eye. A whole sky of rain is one static mesh and one draw.
- **`Light::wind`** (0 calm, 1 a storm) rides in a spare component of the
  frame's uniforms; `storm_light` raises it with the storm.
- **A sticky prop jumps with a snapping hand** (`hand_snap`) instead of
  being let go: found when Holodeck's bow caught on a hauled case.
- `Sim::set_callable` (what a gravity glove may fetch), `Sim::unrope`,
  and three seams on a hauled line: `rope_len`, `rope_hand` (the hand on
  it) and `pay_out` (a load that takes line back). The playground's own
  ropes never pay out.
- Two tests that dropped the bow beside a rope's end now expect what P29
  made of that squeeze: the bow slung while the hand hauls, and back in
  the hand after (`fire_rope.rs`, `bow_minigame.rs`).
- Fixed: `scene::impact_parts` overflowed a `u32` multiply in debug
  builds (it wrapped, as meant, in release).
- **Aim help, off unless a level asks** (`Tuning::rope_assist`, 0 here;
  `Sim::set_rope_target`, `Sim::set_aim_assist`): an arrow loosed within
  a marked prop's cone is turned onto it, with the drop over the
  distance allowed for. Holodeck widens the cone only after misses. The
  playground's own targets are unmarked: its ranges score the player's
  aim, not the game's.
- **A held line is taken anywhere along its first 0.8 m** from the hand
  that has it (`to_held_line`), not only at its end: hand over hand works
  without looking for the tail.
- **`Sim::teleport_arc_seen(eye, from, dir)`**: no arc from a hand the
  eye cannot see (pushed through a wall). `teleport_arc` is unchanged;
  the playground's client does not use the new one yet.
- **A squeeze of the bow hand beside a hauling line never drops the
  bow** (`palm_by_a_rope`, within 0.5 m of the line anywhere along it):
  it is a reach for the line that missed. Two of four blind players lost
  their bow this way while hauling, hand over hand, with the bow hand
  taking its turn. Away from any line the squeeze-and-hold still puts
  the bow down.

## P31. Text keeps out of the way: a computed play-test, panels moved, B or Y hides (2026-12-09)

The owner, in the headset on 2026-12-08: "There were still a lot of
instances of text popping up right in front of my field of view. Like when
I have to shoot the rope arrow that becomes a zip line, the instructions
were right in front of my face. I just need a button to dismiss them, but
also they need to be a little bit farther away." And: where a player is
expected to stand in one place and shoot at another, whether something is
in the way can be computed.

- **It is computed** (`vp_quest/tests/sightlines.rs`, on
  `vp_quest::panels`, the panels' inventory and geometry without a GPU).
  The test drives the real `Play` through every step of both games and
  the hub: it takes the bow or the pistol with scripted hands, stages the
  step, stands where the step is done from (several spots, eyes at 1.45,
  1.6 and 1.8 m), has the character say the step, turns the head onto each
  thing the step has the player look at, aim at or reach for, and fails
  if a panel that is showing has any part within 12° of that line of
  sight (measured from the panel's nearest edge, and only the part of it
  nearer than the target), or lies between the eyes and the hands'
  working space (0.2 to 0.8 m ahead, shoulder width, chest to eye
  height). 12° because a head settles within about 10° of what the eyes
  are on, a drawn bow's riser and arrow hand take about 8° round the
  target, and the aim is held off it for drop and lead. `--no-capture`
  prints how near each panel came.
- **What it found in the game as it was**: 30 cases. The zip-line step in
  all 108 of its checks: Maren stands 6.8 m off, so her line was
  subtitled 1.2 m ahead and 20° below the eye line, and the post on the
  landing field is 26° below it from the cliff's edge; the subtitle was
  dead on it. The same subtitle sat on the fire pits and within 2.5° of
  both landing beacons, and on the breaker lever and the coolant valve.
  Relay Depot's two world panels stood either side of the way ahead at
  eye height: on the line to every drone, the carrier and its weak
  points, and 2.6° and 9.3° off the two padlocks. Beacon Ridge's
  objectives were 8.8° off the top of the raised bridge. The hub was
  clear, and nothing was between the eyes and the hands.
- **The subtitle** (`hud::Subtitle`) is now 1.8 m away, 38° to one side of
  the way the player faced when it was placed and 24° below the eye line:
  beside the gaze and under it, its top edge 12° down, so nothing at eye
  level or above is behind it. Its letters grew with the distance (5 cm
  of cap height, 2.5 cm a metre at the 1.97 m it is read from) and it is
  only as tall as its line needs. It stays put when turned to and follows
  when turned from (25°). It keeps 13° clear of what the step is about
  (`hud::task_points`: the objective marker, the fires in reach, both
  landing beacons, the pistol, the padlocks, the lever and the valve):
  where it would not be, it jumps to the right of the present gaze, or
  the left. It jumps, because a slide would cross the view. A line still
  being said in a game the player has left is no longer subtitled in the
  hub.
- **The world's panels** hang off the lines (`scene.rs`, named
  constants): Relay Depot's objectives high and 62° left of the way
  ahead, Tinker-7's line over the supply locker beside it, both turned to
  the start; Beacon Ridge's objectives further right. The objectives
  panels are as tall as their lists and no taller. Each still reads from
  its start at 2.5 cm a metre (`s3_panels_unoccluded_from_start_poses`).
- **B or Y hides the text near the player** (`play::HIDE`): the subtitle
  for the line being said (pressed again, it is back; the next line, or
  the same step asked for again, is shown), the wrist guide until that
  wrist is lowered, the menu. Those two are the only face buttons with no
  part in any station: X and A are the rope arrow and the magazine, the
  sticks teleport and turn, the left menu button is the menu's. Either
  hand has one, so a full hand does not matter, and a stray press costs
  one line's subtitle and nothing else: the line is still spoken, still
  on the wrist and still behind the menu's "Repeat instructions". Each
  panel says so in small print ("B or Y: hide", "B or Y: close").
  `Controls` is unchanged (Holodeck builds one); `Play::update` reads the
  buttons from the `Touch` it is given.
- **Pictures**: `playground-quest-shot` takes `target=` (a point, or
  `marker`), `gaze=1`, `eye=`, `say=1`, `hide=1`, `gunstep=` and `wave=`,
  enough to draw any step the test names from where it names it.
- **Not done, and what only the headset says**: the subtitle is tested
  against the fixed geometry's lines of sight, not for being seen itself.
  Within about 1.8 m of furniture, part of it can be behind the furniture
  (the breaker cabinet's open door hides its left edge); the line is
  spoken and on the wrist there. A drone is checked where it flies in the
  two seconds after its wave begins, not along its whole patrol. Whether
  1.8 m and 5 cm letters read comfortably, whether 38° to the side is too
  far to glance at, and whether B and Y are found without looking, are
  for the headset.

## P32. A hauling line ends at a reel on the belt (2026-12-09)

The owner, after a session with the rope arrow: "the rope just sort of
hovers in space in front of you... I got the box just kind of dangling
off of the end of the rope, which is floating in the air, and that's not
real. We need a plausible explanation for why the rope is doing something
that is easy to access." The line's near end was a fixed point in the
world, where the arrow was loosed: a load hung from nothing, and the end
stayed behind when the player teleported.

Now the line runs to a **reel on the player's belt** (`rope.rs`,
`belt_pos`): at the hip under the head, round on the side the line runs
out to. What follows from that:

- **It is on the player.** It comes along on a step or a teleport, and a
  load over an edge hangs from the belt.
- **It is taken at the hip.** A free hand takes the line anywhere on its
  first 0.9 m out from the reel (`BELT_TAKE_REACH`), where a grip mark
  rides on it (`GRIP_OUT`, 0.45 m: a forearm ahead of the hip); the other
  hand takes it beyond the first, hand over hand, as before. Held, the
  line is drawn from the load to the hand and down to the reel.
- **Only hands haul.** As the player moves the reel lets line out or
  takes it in to match, so walking away does not drag the load and
  walking toward it leaves no slack. `Sim::rope_len` does not count that
  line: it is still "what hauling shortens and `pay_out` lengthens", so
  Holodeck's river (H11) reads it as before.
- **The reel holds against the load.** A roped thing goes no further from
  the belt than its line unless the game pays line out.
- **One reel, one line.** A rope arrow that bites casts off whatever line
  was on the reel; one that misses costs nothing. A line whose work is
  done (the drawbridge is down) comes off, so none trails after the
  player.

The bow hand slings the bow (P29) when it closes on the line at the belt,
no longer where the arrow was loosed: the hand comes down to the line.
`scene::rope_parts` draws the reel, a belt round the hips while a line is
on it, and the grip mark, for this game and Holodeck. `tests/belt.rs`.

Not chosen: a reel **on the bow** (a bowfishing rig is real, but the bow
goes onto the back while both hands haul, and the line would go with
it); the line's end **on the ground** where the arrow was loosed, fetched
by the gloves (real, and fetched again after every letting go). Not
built: the line does not pull the player, and does not bend round an
edge it runs over. Only a headset says whether the hip is a natural
place to reach for.

## P33. A level says where its board is (2026-12-09)

`room::Level` has a `board: Option<room::Board>`: the surface a marker's
tip inks and the eraser rubs, anywhere and at any tilt, or none. The
playground's level has `Some(room::BOARD)`, so station 6 is as it was;
`Sim::board` says which a simulation was built with, and `Sim::strokes`
are in that board's plane. For Holodeck's sign-in sheet (H20), a board
the size of a page tipped like a lectern. A level without one takes no
ink. The cross a shot leaves on the whiteboard (`mark_board`) still
reads `room::BOARD` directly: it is the playground's own.


## P34. Steered balloons, things that ride on a held tray, a prop put anywhere (2026-12-10)

Holodeck's range and lunch (H34, H35, H37) asked three things of the
simulation, all added, none changing what the playground does:

- **A game steers its balloons** (`Sim::steer_balloon(i, at, v)`): a
  balloon's home is where the game says, moving on at `v` until it is
  steered again, so a balloon steered once a second goes smoothly between.
  `None` floats it where it started, as before. The playground's own
  balloons keep `balloon_at`. **The aim assist leads** a thing on the
  move: the cone is round where it will be when the arrow arrives, three
  passes of distance over speed, not where it is now. A still target is
  as it was.
- **What rests on a held thing goes with it.** A loose dynamic prop in
  contact with a held one and over its footprint (or over one of those,
  three deep: a pile) is moved with the hand that frame, as the held
  thing is. Without it a tray of food slid out from under its food at
  every teleport and snap turn, which move the hands in one frame. Only
  for a held thing: a thing on a table is the table's business.
- **`Sim::place_prop(i, pose, v)`** brings a stashed prop into the world
  anywhere, moving (a handful of food coming apart into bits as it is
  put down). It is `show_prop` and then a pose and a velocity.

Not chosen: making the food's bits children of the tray (a joint each,
broken when tipped: a tray tipped would never spill, or would spill all
at once); steering balloons by force (wobbles, and the assist could not
lead what it could not predict).

## P35. Handfuls, morsels, a rimmed tray, things a hand may not take (2026-12-11)

For Holodeck's lunch, which the owner wanted to be scooping food up with
the hands rather than taking one block of it.

- **A handful** (`Sim::tuck`, `untuck`, `tucked`): a game can have a hand
  carry any number of props at places of its choosing in the hand's
  frame, out of the world's collisions (as a wrist pocket's are); let go
  of, each moves as that part of the hand was moving. None of them is
  held, so the hand can still take something.
- **`Sim::set_takeable(i, false)`**: a hand never takes the prop and a
  glove never calls it. A game that moves a thing itself (food, carried
  in handfuls) marks it. `Sim::let_go(h)` empties a hand without a throw.
- **Morsels**: `PropKind::Rod { radius, half }` (a cylinder: a round of
  carrot), `Pebble(half)` (an ellipsoid: a chickpea) and `Dome(half)`
  (half an ellipsoid, flat face down: half a potato, a curled leaf). The
  lumps collide as convex hulls. They grip (friction 1.0) and roll little
  (angular damping 3), so a tray carried with food on it keeps it.
- **`Model::Tray`**: a plate with a 2.6 cm rim all round.

## P36. A level brings its own anchor plates (2026-12-24)

Holodeck's climbing deck uses the harpoon, and the harpoon's hook knew
only the tower's three plates (`room::ANCHORS`).

- **`room::Level::anchors`**: the plates a hook holds in, as the level
  has them. `Level::playground()` carries `room::ANCHORS`, so the
  playground is as it was; a level with none has nothing for a hook to
  hold in. `Event::Hooked`'s `anchor` is an index into the level's.
- **`Sim::anchors()`** gives them back, for a game that pulls its
  player up to a plate's `stand` itself, as the playground's client
  does.

A `Level` built field by field needs the new field (or
`..Level::default()`).

## P37. A click of the left stick at rest is the menu's too (2026-12-28)

The owner, in Holodeck's Linux program on a Quest 1 under SteamVR: the
menu button opened SteamVR's dashboard and the game's menu never came.
That system's driver gives the left menu button to a program only while
one of its Android games runs; for any other program the press is the
system's, and the game is never told. A runtime is free to do that with
a menu button (the right one has always been the system's), so the menu
needs a second way in that no runtime takes.

`play::controls` now also opens (and shuts) the menu on a click of the
**left stick while it is within `MENU_CLICK_REST` (0.3) of its middle**.
The left stick only aims a teleport, forward, so a click at rest means
nothing else; a click with the stick pushed out is a thumb bearing down
on an aim and is ignored. The right stick's click stays nobody's (P24).
The menu button still works wherever the runtime passes it on. Holodeck
has it through the same function (its H53).
