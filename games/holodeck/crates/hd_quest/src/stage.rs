//! A frame of the game on the GPU: the playground's scene for the level,
//! the props and the hands, and this game's own meshes over it.
//!
//! Three things here are not what they seem (DECISIONS H26, H27, H29):
//! the shuttle's descent is the world drawn lower and farther back, the
//! cabin and the player where they are; the crowd is one mesh, built
//! again every frame; and Deck 7, while its program runs, is not drawn at
//! all: a place is, and its walls only where something is near them.

use glam::{Mat4, Vec3, Vec4};
use hd_sim::level::{self, *};
use hd_sim::lines::Speaker;
use hd_sim::{Beat, Chapter};
use vp_quest::draw;
use vp_quest::render::{Item, Light, MeshId, Renderer};
use vp_quest::scene::{self, Part, Shape};
use vp_quest::text::{PanelSpec, build_panel_mesh};
use vp_sim::facing;

use crate::hud::{HIDE_HINT, SUBTITLE_CAP, SUBTITLE_SIZE, WRIST_CAP, WRIST_SIZE};
use crate::meshes::{self, DECK_LIGHT};
use crate::play::Play;

/// The panels whose text changes: each is rebuilt when its text does.
const SUBTITLE: usize = 0;
const WRIST: usize = 1;
const MENU: usize = 2;
const FORM: usize = 3;

const HOVER: [u8; 3] = [70, 150, 170];
const RAY_ON: [u8; 3] = [150, 240, 250];
const RAY_IDLE: [u8; 3] = [120, 130, 150];
/// The deck's lights on emergency power.
const EMERGENCY: [u8; 3] = [255, 70, 40];
/// How see-through the pavilion's and the shuttle's glass is.
const GLASS: f32 = 0.2;
/// How far over the watch its arrow floats, m.
pub const NEEDLE_UP: f32 = 0.085;

pub struct Stage {
    base: draw::Scene,
    grid: MeshId,
    curtain: MeshId,
    pad: MeshId,
    water: MeshId,
    guide: MeshId,
    surveyor: MeshId,
    shimmer: MeshId,
    rain: MeshId,
    motes: MeshId,
    deck_shell: MeshId,
    deck_furniture: MeshId,
    glass: MeshId,
    shuttle: MeshId,
    shuttle_glass: MeshId,
    hatch: MeshId,
    hatch_glass: MeshId,
    door: MeshId,
    door_locked: MeshId,
    watch: MeshId,
    watch_tabs: MeshId,
    watch_band: MeshId,
    needle: MeshId,
    range: MeshId,
    /// Built again each frame: the crowd, and the deck's walls where
    /// something is near them.
    people: MeshId,
    wall_grid: MeshId,
    /// The ink on the sheet, and the revision of it on the GPU.
    ink: MeshId,
    ink_rev: Option<u64>,
    panels: [MeshId; 4],
    /// The text each panel's mesh was built from.
    keys: [String; 4],
}

impl Stage {
    pub fn new(r: &mut Renderer) -> Result<Stage, String> {
        let empty = vp_quest::mesh::Mesh::default();
        Ok(Stage {
            base: draw::Scene::for_level(r, &meshes::statics())?,
            grid: r.upload(&meshes::grid())?,
            curtain: r.upload(&meshes::curtain())?,
            pad: r.upload(&meshes::pad())?,
            water: r.upload(&meshes::water())?,
            guide: r.upload(&meshes::guide())?,
            surveyor: r.upload(&meshes::surveyor())?,
            shimmer: r.upload(&meshes::shimmer())?,
            rain: r.upload(&meshes::rain())?,
            motes: r.upload(&meshes::motes())?,
            deck_shell: r.upload(&meshes::deck_shell())?,
            deck_furniture: r.upload(&meshes::deck_furniture())?,
            glass: r.upload(&meshes::glass())?,
            shuttle: r.upload(&meshes::shuttle())?,
            shuttle_glass: r.upload(&meshes::shuttle_glass())?,
            hatch: r.upload(&meshes::hatch())?,
            hatch_glass: r.upload(&meshes::hatch_glass())?,
            door: r.upload(&meshes::door(false))?,
            door_locked: r.upload(&meshes::door(true))?,
            watch: r.upload(&meshes::watch())?,
            watch_tabs: r.upload(&meshes::watch_tabs())?,
            watch_band: r.upload(&meshes::watch_band())?,
            needle: r.upload(&meshes::needle())?,
            range: r.upload(&meshes::range())?,
            people: r.upload(&empty)?,
            wall_grid: r.upload(&empty)?,
            ink: r.upload(&empty)?,
            ink_rev: None,
            panels: [
                r.upload(&empty)?,
                r.upload(&empty)?,
                r.upload(&empty)?,
                r.upload(&empty)?,
            ],
            keys: Default::default(),
        })
    }

    /// Panel `k` with `spec`'s text, rebuilt if that changed.
    fn panel(&mut self, r: &mut Renderer, k: usize, spec: &PanelSpec) -> Result<MeshId, String> {
        let key = format!("{}\n{}\n{}", spec.title, spec.body, spec.footer);
        if self.keys[k] != key {
            r.replace(self.panels[k], &build_panel_mesh(spec))?;
            self.keys[k] = key;
        }
        Ok(self.panels[k])
    }

    /// What this frame draws, and its soft shadows.
    pub fn frame(
        &mut self,
        r: &mut Renderer,
        play: &Play,
    ) -> Result<(Vec<Item>, Vec<Vec4>), String> {
        let g = &play.game;
        let sim = &g.sim;
        let head = play.head.position;
        // The shuttle on its way down: the world is drawn where it would
        // be seen from the cabin, and the cabin, the hands and the panels
        // where the simulation has them (`Game::descent`).
        let offset = g.descent().unwrap_or(Vec3::ZERO);
        let flying = offset.length_squared() > 1e-6;
        // Deck 7 showing a place: neither the room nor the world is drawn.
        let place = play.scene >= 0.5;
        let see_through = |a: f32| Vec4::new(0.0, 0.0, 0.0, a);
        // A mesh built about the world's origin, far from which the
        // player may stand: never culled by its origin's distance.
        let fixed = |mesh: MeshId| Item::new(mesh, Mat4::IDENTITY).cull_at(head);

        // The props: the hatch, the door and the watch are this game's own
        // meshes; nothing on the ground is drawn from the air; and in the
        // deck's place only what is in the deck is there.
        let ids = &g.props;
        let all = sim.prop_views();
        let hands = sim.hand_views();
        let mut props = all.clone();
        for (k, p) in props.iter_mut().enumerate() {
            let own = k == ids.hatch || k == ids.door || k == ids.watch;
            let outside = place && p.held.is_none() && !level::in_deck(p.pose.position);
            if own || flying || outside {
                p.hidden = true;
            }
        }
        let (sim_parts, blobs) =
            scene::sim_parts(&props, &hands, &sim.button_views(), head, play.time);

        // The world: all that the descent moves.
        let mut parts = Vec::new();
        if !place {
            let mut statics = Part::new(Shape::Statics, Mat4::IDENTITY, [255; 3]);
            statics.cull_pos = Some(head);
            parts.push(statics);
        }
        parts.extend(scene::impact_parts(&sim.impact_views()));
        parts.extend(scene::rope_parts(&sim.rope_views(), head));
        if let Some(at) = play.marker() {
            parts.extend(scene::objective_marker_parts(at, head, play.time));
        }
        let mut items = self.base.items(&parts);

        // The deck's light: steady with power, guttering as it goes, then
        // the emergency lamps' red.
        let dark = g.dark_for();
        let (deck_color, deck_level) = if g.power() {
            (DECK_LIGHT, 0.85 + 0.08 * (play.time * 1.3).sin())
        } else if dark < 5.0 {
            let gutter = ((dark * 31.0).sin() * (dark * 12.7).sin()).abs();
            (DECK_LIGHT, 0.85 * (1.0 - dark / 5.0) * gutter)
        } else {
            (EMERGENCY, 0.30 + 0.05 * (play.time * 2.1).sin())
        };
        // The room becoming a place and back: its grid flares, the place
        // is there, and the lines die away over it.
        let turning = 1.0 - (2.0 * play.scene - 1.0).abs();
        let grid_level = if place {
            deck_level * turning
        } else {
            deck_level * (1.0 + 2.5 * turning)
        };
        if grid_level > 0.01 {
            let mut grid = fixed(self.grid).srgb(deck_color);
            grid.color *= grid_level;
            items.push(grid);
        }
        items.push(fixed(self.deck_furniture));
        if place {
            items.push(fixed(self.range));
            // The room's real walls, where a hand, the head or an arrow
            // is at them.
            let mut probes = vec![(head, 0.9)];
            probes.extend(
                hands
                    .iter()
                    .filter_map(|h| h.pose)
                    .map(|p| (p.position, 1.0)),
            );
            probes.extend(
                ids.arrows
                    .iter()
                    .map(|&k| all[k])
                    .filter(|p| !p.hidden && p.held.is_none())
                    .map(|p| (p.pose.position, 0.75)),
            );
            let walls = meshes::wall_grid(&probes);
            if !walls.indices.is_empty() {
                r.replace(self.wall_grid, &walls)?;
                let mut it = fixed(self.wall_grid).srgb([255; 3]);
                it.color *= deck_level;
                items.push(it);
            }
        } else {
            items.push(fixed(self.deck_shell));
            // Deck 7's door: in the arch, or on its way into the wall.
            if g.door() < 0.999 {
                // Shut to a newcomer with no watch yet, it says why.
                let locked = g.chapter_played() == hd_sim::Chapter::Arrival && g.watch().is_none();
                let door = if locked { self.door_locked } else { self.door };
                items.push(Item::new(door, all[ids.door].pose.to_mat4()));
            }
            if !sim.strokes().is_empty() || self.ink_rev.is_some() {
                let rev = sim.ink_rev();
                if self.ink_rev != Some(rev) {
                    let ink = vp_quest::mesh::ink_on(&level::SHEET, sim.strokes());
                    r.replace(self.ink, &ink)?;
                    self.ink_rev = Some(rev);
                }
                if !sim.strokes().is_empty() {
                    items.push(fixed(self.ink));
                }
            }
            // The crowd and the clerk.
            if g.chapter_played() == Chapter::Arrival {
                let eye = head + offset;
                let crowd = meshes::people(g.people(), g.clerk(), play.time, eye);
                if !crowd.indices.is_empty() {
                    r.replace(self.people, &crowd)?;
                    items.push(fixed(self.people));
                }
            }
        }
        if g.beat() == Beat::Haul {
            let mut pad = Item::new(self.pad, Mat4::IDENTITY).srgb(DECK_LIGHT);
            pad.color *= 0.9 + 0.4 * (play.time * 3.0).sin();
            items.push(pad);
        }
        let figure = |mesh, at: Vec3, yaw: f32| {
            Item::new(mesh, Mat4::from_rotation_translation(facing(yaw), at))
        };
        // Ines: turned to whoever is looking, bobbing as she calls.
        if !place {
            let ines = g.surveyor();
            let to = head - ines.at;
            let hail = if ines.hailing {
                0.05 * (play.time * 7.0).sin().abs()
            } else {
                0.0
            };
            items.push(figure(
                self.surveyor,
                ines.at + Vec3::Y * hail,
                to.x.atan2(-to.z),
            ));
        }

        // The see-through things, far to near enough: water, the glass,
        // the threshold, the guide, what the deck makes and unmakes.
        let water_tone = Vec3::splat(1.0 - 0.45 * play.storm);
        let mut water = |lo: glam::Vec2, hi: glam::Vec2, y: f32| {
            let mid = 0.5 * (lo + hi);
            let size = hi - lo;
            let mut it = Item::new(
                self.water,
                Mat4::from_translation(Vec3::new(mid.x, y, mid.y))
                    * Mat4::from_scale(Vec3::new(size.x, 1.0, size.y)),
            )
            .tint(see_through(0.8))
            .cull_at(head);
            it.color = water_tone;
            if !place {
                items.push(it);
            }
        };
        // The river, as far up and down as the land goes.
        water(
            glam::Vec2::new(RIVER_X.0, -420.0),
            glam::Vec2::new(RIVER_X.1, 420.0),
            WATER_Y,
        );
        if play.cut > 0.02 {
            let y = BED_Y + 0.02 + (WATER_Y - BED_Y - 0.02) * play.cut;
            water(CUT_A.0, CUT_A.1, y);
            water(CUT_B.0, CUT_B.1, y);
        }
        let hollow = level::hollow_water(g.flood());
        if hollow > HOLLOW_Y + 0.01 {
            water(HOLLOW.0, HOLLOW.1, hollow);
        }
        if !place {
            items.push(fixed(self.glass).srgb([255; 3]).tint(see_through(GLASS)));
        }
        // The threshold's light is the Rule's: none before the Rule.
        if g.rule_runs() && !place && deck_level > 0.02 && (g.power() || dark < 5.0) {
            let alpha = 0.30 * deck_level;
            items.push(
                Item::new(self.curtain, Mat4::IDENTITY)
                    .srgb(DECK_LIGHT)
                    .tint(see_through(alpha)),
            );
        }
        let guide = g.guide();
        if guide.presence > 0.02 {
            let nod = if guide.speaking {
                1.0 + 0.012 * (play.time * 9.0).sin()
            } else {
                1.0
            };
            let mut it = figure(self.guide, guide.at, guide.yaw)
                .srgb([235, 250, 255])
                .tint(see_through(guide.presence.min(0.999)));
            it.model *= Mat4::from_scale(Vec3::new(1.0, nod, 1.0));
            items.push(it);
        }
        for s in g.shimmers() {
            let t = s.age.clamp(0.0, 1.0);
            // Made: gathers in. Unmade: bursts out.
            let size = if s.made { 0.9 - 0.7 * t } else { 0.2 + 0.9 * t };
            items.push(
                Item::new(
                    self.shimmer,
                    Mat4::from_translation(s.at) * Mat4::from_scale(Vec3::splat(size)),
                )
                .srgb(DECK_LIGHT)
                .tint(see_through(0.7 * (1.0 - t))),
            );
        }

        // Water thrown up: a ring that widens and sinks, and drops that
        // go up and out and fall back.
        for s in g.splashes() {
            let t = s.age.clamp(0.0, 1.0);
            let white = [226, 240, 248];
            let fade = 0.8 * (1.0 - t) * (1.0 - t);
            let wide = s.size * (0.25 + 0.75 * t.sqrt());
            items.push(
                Item::new(
                    self.shimmer,
                    Mat4::from_translation(s.at)
                        * Mat4::from_scale(Vec3::new(wide, 0.5 * (1.0 - t) + 0.04, wide)),
                )
                .srgb(white)
                .tint(see_through(fade)),
            );
            for k in 0..7 {
                let a = k as f32 * 0.9 + s.at.x;
                let out = 0.5 * s.size * (0.35 + 0.1 * (k % 3) as f32) * t;
                let up = (1.6 + 0.5 * (k % 2) as f32) * s.size * 0.4;
                let y = up * 4.0 * t * (0.75 - t);
                if y < -0.05 {
                    continue;
                }
                items.push(
                    Item::new(
                        self.shimmer,
                        Mat4::from_translation(s.at + Vec3::new(a.cos() * out, y, a.sin() * out))
                            * Mat4::from_scale(Vec3::splat(0.09 + 0.05 * (k % 2) as f32)),
                    )
                    .srgb(white)
                    .tint(see_through(0.85 * (1.0 - t))),
                );
            }
        }

        // All of that is the world: from the shuttle on its way down, it
        // is below and ahead.
        if flying {
            let down = Mat4::from_translation(-offset);
            for it in &mut items {
                it.model = down * it.model;
                it.cull_pos = Some(head);
            }
        }

        // The shuttle, where it lands: its hull, its hatch at its swing,
        // and their glass.
        if !place {
            let hatch = all[ids.hatch].pose.to_mat4();
            items.push(fixed(self.shuttle));
            items.push(Item::new(self.hatch, hatch));
            items.push(
                fixed(self.shuttle_glass)
                    .srgb([255; 3])
                    .tint(see_through(GLASS)),
            );
            items.push(
                Item::new(self.hatch_glass, hatch)
                    .srgb([255; 3])
                    .tint(see_through(GLASS)),
            );
        }

        // The props and the hands, the arc being aimed, the panel being
        // pointed at: its row's highlight, the hands' rays.
        let mut parts = sim_parts;
        if let Some(aim) = &play.aim {
            parts.extend(scene::teleport_parts(aim));
        }
        for p in [&play.menu, &play.form].into_iter().flatten() {
            if let Some(k) = p.hover {
                let (y, half) = p.row_y(k);
                let size = Vec3::new(0.5 * p.size.0 - 0.02, half - 0.002, 0.0008);
                let mut hl = Part::new(
                    Shape::Gauge,
                    p.model()
                        * Mat4::from_translation(Vec3::new(0.0, y, 0.002))
                        * Mat4::from_scale(size),
                    HOVER,
                );
                hl.keep = true;
                parts.push(hl);
            }
            for ray in p.rays.iter().flatten() {
                let color = if ray.item.is_some() { RAY_ON } else { RAY_IDLE };
                parts.extend(scene::line(ray.from, ray.to, 0.004, Shape::Beam, color));
            }
        }
        items.extend(self.base.items(&parts));

        // The watch: on the desk or in a hand with its strap open, or on
        // the wrist that wears it.
        let worn = g.watch().and_then(|h| hands[h].pose.map(|p| (h, p)));
        if let Some((_, hand)) = worn {
            let model = Mat4::from_rotation_translation(
                hand.rotation,
                hand.apply(level::WRIST + Vec3::Y * WATCH_HALF.y),
            );
            items.push(Item::new(self.watch, model));
            items.push(Item::new(self.watch_band, model));
        } else if !all[ids.watch].hidden && !flying && !place {
            let model = all[ids.watch].pose.to_mat4();
            items.push(Item::new(self.watch, model));
            items.push(Item::new(self.watch_tabs, model));
        }
        // Its arrow, while the watch is being read: a needle lying level
        // over it, pointing along the way to go.
        if let (Some((h, hand)), Some(way)) = (worn, g.waypoint())
            && play.wrist.hand() == Some(h)
        {
            let over = hand.apply(level::WRIST) + Vec3::Y * NEEDLE_UP;
            let to = way.at - over;
            let yaw = to.x.atan2(-to.z);
            items.push(Item::new(
                self.needle,
                Mat4::from_rotation_translation(facing(yaw), over),
            ));
        }

        // The air: the deck's sparks inside it while it has power, pollen
        // out in the fair day (and in the day the deck shows), rain as the
        // storm comes over. None in the shuttle or under the pavilion's
        // glass.
        let indoors = level::in_deck(head);
        let enclosed = level::in_cabin(head) || level::in_atrium(head);
        let storm = play.storm.clamp(0.0, 1.0);
        let (mote, thick) = if enclosed {
            ([0; 3], 0.0)
        } else if indoors && !place {
            (DECK_LIGHT, if g.power() { 0.75 } else { 0.0 })
        } else {
            ([255, 236, 170], 0.7 * (1.0 - 2.5 * storm).max(0.0))
        };
        if thick > 0.02 {
            items.push(
                Item::new(self.motes, Mat4::IDENTITY)
                    .srgb(mote)
                    .tint(see_through(thick)),
            );
        }
        // Rain is drawn round the eye: under a roof there is none to
        // draw (and none falls through the roof).
        let dry = indoors || enclosed || level::under_roof(head);
        if !dry && storm > 0.08 {
            items.push(
                Item::new(self.rain, Mat4::IDENTITY)
                    .tint(see_through(((storm - 0.08) * 1.8).min(0.999))),
            );
        }

        // The panels.
        let bg = [22, 26, 34];
        if let (Some(model), Some(saying)) = (play.subtitle.model(), g.saying()) {
            let mesh = self.panel(
                r,
                SUBTITLE,
                &PanelSpec {
                    title: saying.line.speaker.name(),
                    body: saying.line.text,
                    footer: HIDE_HINT,
                    width: SUBTITLE_SIZE.0,
                    height: play.subtitle.height,
                    cap_height: SUBTITLE_CAP,
                    accent: match saying.line.speaker {
                        Speaker::Guide => DECK_LIGHT,
                        Speaker::Surveyor => [226, 190, 120],
                        Speaker::Pilot => [150, 200, 236],
                        Speaker::Clerk => [214, 206, 180],
                    },
                    bg,
                },
            )?;
            items.push(Item::new(mesh, model).kept());
        }
        if let Some(model) = play.wrist.shown {
            let (objective, footer) = play.wrist_text();
            let mesh = self.panel(
                r,
                WRIST,
                &PanelSpec {
                    title: "OBJECTIVE",
                    body: objective,
                    footer: &footer,
                    width: WRIST_SIZE.0,
                    height: WRIST_SIZE.1,
                    cap_height: WRIST_CAP,
                    accent: DECK_LIGHT,
                    bg,
                },
            )?;
            items.push(Item::new(mesh, model).kept());
        }
        for (k, p) in [(MENU, &play.menu), (FORM, &play.form)] {
            if let Some(p) = p {
                let body = p.body();
                let mesh = self.panel(r, k, &p.spec(&body))?;
                items.push(Item::new(mesh, p.model()).kept());
            }
        }
        Ok((items, blobs))
    }
}

/// The light: the deck's fair day, going to a storm's dusk as the water
/// rises (`Play::storm`); and from the shuttle on its way down, the land
/// coming up through haze that thins as it nears.
pub fn light(play: &Play) -> Light {
    let s = play.storm.clamp(0.0, 1.0);
    let mix = |a: [f32; 3], b: [f32; 3]| Vec3::from(a).lerp(Vec3::from(b), s);
    let high = play.game.descent().map_or(0.0, |o| {
        (o.length() / DESCENT_FROM.length()).clamp(0.0, 1.0)
    });
    Light {
        sun: Vec3::new(0.45, 0.8, 0.35).normalize(),
        sun_color: mix([1.95, 1.8, 1.55], [0.5, 0.56, 0.68]),
        exposure: 0.62 - 0.06 * s,
        zenith: mix([0.26, 0.46, 0.74], [0.07, 0.09, 0.13]),
        horizon: mix([0.72, 0.82, 0.78], [0.26, 0.3, 0.33]),
        fog: 0.009 + 0.022 * s + 0.012 * high,
        ground: mix([0.2, 0.26, 0.16], [0.09, 0.11, 0.1]),
        // A breeze on the fair day; the storm's wind as it comes.
        wind: 0.12 + 0.88 * s,
    }
}
