# Rover

Drive Rover, a four-wheel-drive crawler robot, out of its workshop on a
foggy ridge, round the yard among the robots being worked on, down a dirt
road and a trail through the redwoods and over the rock garden round the
corner; or over a test pad: bumps, a ramp
onto a deck, a flight of ledges and some rocks. The same simulation runs
headless, deterministic and about 50x faster than real time, as an
environment for training a driving policy.

    cargo run --release -p rv_game                  # the desktop client
    cargo run --release -p rv_sim --example probe   # the vehicle model's numbers

Keys: W/S drive, A/D steer, Shift crawl, Space stop, M steering mode
(skid, front, four-wheel), C camera, E the workshop's door, 1-7 the
workshop, yard, lounge, rock garden, forest road, grove and highway gate,
8-9 the test pad, N the next spot, R back to the spot, F5 reads `assets/rover.toml` again. A gamepad works too (triggers
drive, left stick steers).

In a Quest (`./quest.sh --install`), stand beside Rover and
drive it like the real robot, or ride on its mast: triggers drive, the left
stick steers, A stands or rides, the left grip works the door (`crates/rv_quest/README.md`).

The vehicle's numbers are all in `assets/rover.toml`. How it is built:
`CLAUDE.md`, `docs/DECISIONS.md`.
