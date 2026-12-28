//! A frame of the game on the GPU: the playground's scene for the level,
//! the props and the hands, and this game's own meshes over it.
//!
//! Three things here are not what they seem (DECISIONS H26, H27, H35):
//! the shuttle's descent is the world drawn lower and farther back, the
//! cabin and the player where they are; the crowd is one mesh, built
//! again every frame; and Deck 7's program is a place of its own a
//! kilometre away, drawn instead of the world while the player is in it,
//! with a curtain of light in the arch so that the room behind the door
//! is never seen before it is revealed.

use glam::{Mat4, Quat, Vec3, Vec4};
use hd_sim::level::{self, *};
use hd_sim::lines::Speaker;
use pk_xr::view::Eye;
use vp_quest::draw;
use vp_quest::render::{Item, Light, MeshId, MeshStore, Portal};
use vp_quest::scene::{self, Part, Shape};
use vp_quest::text::{PanelSpec, build_panel_mesh};
use vp_sim::facing;

use crate::hud::{HIDE_HINT, SUBTITLE_CAP, SUBTITLE_SIZE, WRIST_CAP, WRIST_SIZE};
use crate::meshes::{self, DECK_LIGHT};
use crate::play::Play;
use vp_quest::play::Aim;
use vp_sim::teleport::Arc;

/// The panels whose text changes: each is rebuilt when its text does.
const SUBTITLE: usize = 0;
const WRIST: usize = 1;
const MENU: usize = 2;

const HOVER: [u8; 3] = [70, 150, 170];
const RAY_ON: [u8; 3] = [150, 240, 250];
const RAY_IDLE: [u8; 3] = [120, 130, 150];
/// How see-through the pavilion's and the shuttle's glass is.
const GLASS: f32 = 0.2;
/// How far over the watch its arrow floats, m.
pub const NEEDLE_UP: f32 = 0.085;

pub struct Stage {
    base: draw::Scene,
    grid: MeshId,
    curtain: MeshId,
    water: MeshId,
    guide: MeshId,
    shimmer: MeshId,
    motes: MeshId,
    deck_shell: MeshId,
    /// Deck 7's arch's room-side face, for the portal's plug.
    plug: MeshId,
    /// Before the program, from the atrium: the range as seen through the
    /// open arch, and the arch's plug ([`Stage::portal`]).
    portal_items: Vec<Item>,
    portal_plug: Vec<Item>,
    deck5: MeshId,
    /// Deck 6's program, the Yard.
    yard: MeshId,
    /// Built again each frame: the tentacles, in Deck 5.
    tentacles: MeshId,
    tentacle_band: MeshId,
    suit_cuff: MeshId,
    /// Deck 5's belt: its slats (moved as it runs), the rocks on it
    /// (built again each frame), and the board's words (built again when
    /// they change).
    belt_slats: MeshId,
    rocks: MeshId,
    board: MeshId,
    board_text: String,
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
    bell: MeshId,
    bird_body: MeshId,
    bird_wing: MeshId,
    /// Built again each frame: the crowd and the staff.
    people: MeshId,
    /// The ink on the sheet, and the revision of it on the GPU.
    ink: MeshId,
    ink_rev: Option<u64>,
    panels: [MeshId; 3],
    /// The text each panel's mesh was built from.
    keys: [String; 3],
}

impl Stage {
    pub fn new(r: &mut dyn MeshStore) -> Result<Stage, String> {
        let empty = vp_quest::mesh::Mesh::default();
        Ok(Stage {
            base: draw::Scene::for_level(r, &meshes::statics())?,
            grid: r.upload(&meshes::grid())?,
            curtain: r.upload(&meshes::curtain())?,
            water: r.upload(&meshes::water())?,
            guide: r.upload(&meshes::guide())?,
            shimmer: r.upload(&meshes::shimmer())?,
            motes: r.upload(&meshes::motes())?,
            deck_shell: r.upload(&meshes::deck_shell())?,
            plug: r.upload(&meshes::arch_plug())?,
            portal_items: Vec::new(),
            portal_plug: Vec::new(),
            deck5: r.upload(&meshes::deck5_room())?,
            yard: r.upload(&crate::yard::yard())?,
            tentacles: r.upload(&empty)?,
            tentacle_band: r.upload(&meshes::tentacle_band(hd_sim::tentacle::RADIUS))?,
            suit_cuff: r.upload(&meshes::suit_cuff(hd_sim::tentacle::RADIUS))?,
            belt_slats: r.upload(&meshes::belt_slats())?,
            rocks: r.upload(&empty)?,
            board: r.upload(&empty)?,
            board_text: String::new(),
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
            bell: r.upload(&meshes::bell())?,
            bird_body: r.upload(&meshes::bird_body())?,
            bird_wing: r.upload(&meshes::bird_wing())?,
            people: r.upload(&empty)?,
            ink: r.upload(&empty)?,
            ink_rev: None,
            panels: [r.upload(&empty)?, r.upload(&empty)?, r.upload(&empty)?],
            keys: Default::default(),
        })
    }

    /// The range seen through Deck 7's open arch, this frame, by `eyes`
    /// into a view `w`×`h`: for the renderer's `draw_portal`. `None` when
    /// the arch shows nothing of it.
    pub fn portal(&self, eyes: &[Eye], w: i32, h: i32) -> Option<Portal<'_>> {
        if self.portal_items.is_empty() {
            return None;
        }
        let rect = vp_quest::render::portal_rect(&meshes::arch_opening(), eyes, w, h)?;
        Some(Portal {
            items: &self.portal_items,
            rect,
            plug: &self.portal_plug,
        })
    }

    /// Panel `k` with `spec`'s text, rebuilt if that changed.
    fn panel(
        &mut self,
        r: &mut dyn MeshStore,
        k: usize,
        spec: &PanelSpec,
    ) -> Result<MeshId, String> {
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
        r: &mut dyn MeshStore,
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
        // In Deck 7's program: the range, and nothing of the world.
        let place = play.in_program();
        // In Deck 5: its room, and nothing of the world either.
        let five = level::in_deck5(head);
        // In Deck 6: its yard.
        let six = level::in_deck6(head);
        let apart = place || five || six;
        let see_through = |a: f32| Vec4::new(0.0, 0.0, 0.0, a);
        // A mesh built about the world's origin, far from which the
        // player may stand: never culled by its origin's distance.
        let fixed = |mesh: MeshId| Item::new(mesh, Mat4::IDENTITY).cull_at(head);

        // The props: the hatch, the door, the watch, the bell and the
        // birds are this game's own meshes; nothing on the ground is
        // drawn from the air; and what is in the program is there only
        // to whoever is (and the world's only to whoever is not).
        let ids = &g.props;
        let all = sim.prop_views();
        let hands = sim.hand_views();
        let mut props = all.clone();
        for (k, p) in props.iter_mut().enumerate() {
            let own =
                k == ids.hatch || k == ids.door || k == ids.watch || k == ids.bell || ids.bird(k);
            let outside = p.held.is_none()
                && (level::in_program(p.pose.position) != place
                    || level::in_deck5(p.pose.position) != five
                    || level::in_deck6(p.pose.position) != six);
            if own || flying || outside {
                p.hidden = true;
            }
        }
        // Where an arm is a tentacle, no hand is drawn on it.
        let tentacles = g.tentacles();
        let mut shown = hands;
        for (h, t) in tentacles.iter().enumerate() {
            if t.is_some() {
                shown[h].pose = None;
            }
        }
        let (sim_parts, blobs) =
            scene::sim_parts(&props, &shown, &sim.button_views(), head, play.time);

        // The world: all that the descent moves.
        let mut parts = Vec::new();
        if !apart {
            let mut statics = Part::new(Shape::Statics, Mat4::IDENTITY, [255; 3]);
            statics.cull_pos = Some(head);
            parts.push(statics);
        }
        parts.extend(scene::impact_parts(&sim.impact_views()));
        parts.extend(scene::rope_parts(&sim.rope_views(), head));
        // The line gun's hook and line, and where a hook fired now would
        // go: green into a plate, red anywhere else.
        if six {
            parts.extend(scene::harpoon_parts(sim));
        }
        if let Some(at) = play.marker() {
            parts.extend(scene::objective_marker_parts(at, head, play.time));
        }
        let mut items = self.base.items(&parts);

        // The deck's light, and its grid: there all along, unseen behind
        // the curtain in its arch until the program ends round the player;
        // then it flares and settles.
        let (deck_color, deck_level) = (DECK_LIGHT, 0.85 + 0.08 * (play.time * 1.3).sin());
        let flare = play.revealed.map_or(0.0, |t| {
            (1.0 - t / crate::play::REVEAL_SECS).clamp(0.0, 1.0)
        });
        // Before the program has ended the grid is not drawn: nothing in
        // the room says deck until the end (H34, H36).
        let room_shown = play.revealed.is_some();
        if !apart && room_shown {
            let mut grid = fixed(self.grid).srgb(deck_color);
            grid.color *= deck_level * (1.0 + 2.5 * flare);
            items.push(grid);
        }
        if six {
            items.push(fixed(self.yard));
        }
        if five {
            items.push(fixed(self.deck5));
            // The belt, running; the rocks; the board.
            let m = g.mine();
            let slide = m.travel % meshes::SLAT;
            items.push(Item::new(
                self.belt_slats,
                Mat4::from_translation(hd_sim::mine::belt_way() * slide),
            ));
            if !m.rocks.is_empty() {
                r.replace(self.rocks, &meshes::rocks(&m.rocks))?;
                items.push(fixed(self.rocks).kept());
            }
            let left = m
                .shift
                .map(|t| (hd_sim::mine::SHIFT - t).max(0.0).ceil() as u32);
            let text = format!(
                "SORTED {}   WRONG {}   MISSED {}\n{}",
                m.tally.sorted(),
                m.tally.wrong,
                m.tally.lost,
                match left {
                    Some(t) => format!("SHIFT {}:{:02}   PACE {:.1}", t / 60, t % 60, m.pace),
                    None if m.done() => "SHIFT OVER".into(),
                    None => "READY".into(),
                }
            );
            if text != self.board_text {
                r.replace(self.board, &meshes::board_words(&text))?;
                self.board_text = text;
            }
            // No grid: the deck's program, the ore bay, is all round.
            items.push(fixed(self.board));
        } else if place {
            items.push(fixed(self.range));
            // In the program the guide is a person like any other, a
            // warden on the range: nothing says deck until the end (H34).
            let guide = g.guide();
            if guide.presence > 0.5 {
                let her = hd_sim::ClerkView {
                    at: guide.at,
                    yaw: guide.yaw,
                    speaking: guide.speaking,
                    hailing: false,
                    offering: false,
                };
                let eye = head + offset;
                let mesh = meshes::people(&[], &[(her, meshes::GUIDE_LOOK)], play.time, eye);
                r.replace(self.people, &mesh)?;
                items.push(fixed(self.people));
            }
        } else {
            items.push(fixed(self.deck_shell));
            // Deck 7's door: in the arch, or on its way into the wall.
            if g.door() < 0.999 {
                // Shut to a newcomer with no watch yet, it says why.
                let door = if g.watch().is_none() {
                    self.door_locked
                } else {
                    self.door
                };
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
            // The crowd, the clerk and the cook.
            let eye = head + offset;
            let staff = [
                (g.clerk(), meshes::CLERK_LOOK),
                (g.cook(), meshes::COOK_LOOK),
            ];
            let crowd = meshes::people(g.people(), &staff, play.time, eye);
            if !crowd.indices.is_empty() {
                r.replace(self.people, &crowd)?;
                items.push(fixed(self.people));
            }
        }
        let figure = |mesh, at: Vec3, yaw: f32| {
            Item::new(mesh, Mat4::from_rotation_translation(facing(yaw), at))
        };
        // The bell, swinging as its prop does; the paper birds, beating
        // their wings, nose along the way they go.
        if place {
            let bell = &all[ids.bell];
            if !bell.hidden {
                items.push(Item::new(self.bell, bell.pose.to_mat4()));
            }
            for &b in &ids.birds {
                let p = &all[b];
                if p.hidden {
                    continue;
                }
                let v = sim.prop_velocity(b);
                let yaw = if v.x.hypot(v.z) > 0.05 {
                    v.x.atan2(-v.z)
                } else {
                    b as f32
                };
                let body = Mat4::from_rotation_translation(facing(yaw), p.pose.position);
                let beat = 0.7 * (play.time * 9.0 + b as f32 * 1.3).sin();
                items.push(Item::new(self.bird_body, body));
                for side in [1.0f32, -1.0] {
                    items.push(Item::new(
                        self.bird_wing,
                        body * Mat4::from_scale(Vec3::new(side, 1.0, 1.0))
                            * Mat4::from_rotation_z(beat),
                    ));
                }
            }
        }
        // The see-through things, far to near enough: water, the glass,
        // the threshold, the guide, what the deck makes and unmakes.
        let mut water = |lo: glam::Vec2, hi: glam::Vec2, y: f32| {
            let mid = 0.5 * (lo + hi);
            let size = hi - lo;
            let it = Item::new(
                self.water,
                Mat4::from_translation(Vec3::new(mid.x, y, mid.y))
                    * Mat4::from_scale(Vec3::new(size.x, 1.0, size.y)),
            )
            .tint(see_through(0.8))
            .cull_at(head);
            if !apart {
                items.push(it);
            }
        };
        // The river, as far up and down as the land goes.
        water(
            glam::Vec2::new(RIVER_X.0, -420.0),
            glam::Vec2::new(RIVER_X.1, 420.0),
            WATER_Y,
        );
        // The cut off it, full.
        water(CUT_A.0, CUT_A.1, WATER_Y);
        water(CUT_B.0, CUT_B.1, WATER_Y);
        if !apart {
            items.push(fixed(self.glass).srgb([255; 3]).tint(see_through(GLASS)));
        }
        // Through the arch while its door is open, before the program: the
        // range itself, where it will be when the player steps through
        // (DECISIONS H42); the room behind is not seen until the program
        // ends in it.
        self.portal_items.clear();
        self.portal_plug.clear();
        let portal = !place && !five && !flying && g.door() > 0.001 && play.revealed.is_none();
        if portal {
            self.portal_items
                .push(Item::new(self.range, Mat4::from_translation(-level::PROGRAM)).cull_at(head));
            self.portal_plug.push(fixed(self.plug));
            // An arc aimed through the arch: what of it is past the plug
            // would be hidden with the room, so it is drawn with the
            // range, where it will come down (H52).
            if let Some(aim) = &play.aim {
                self.portal_items
                    .extend(self.base.items(&arc_through_arch(aim)));
            }
        }
        // Where there is no portal (a headless shot told so), the curtain
        // of light it replaced (H36).
        if !portal && !place && g.door() > 0.001 && play.revealed.is_none() {
            let alpha = 0.92;
            items.push(
                Item::new(self.curtain, Mat4::IDENTITY)
                    .srgb(DECK_LIGHT)
                    .tint(see_through(alpha)),
            );
        }
        let guide = g.guide();
        if guide.presence > 0.02 && !place {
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
        if !apart {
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
        for p in play.menu.iter() {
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
        if let Some((h, hand)) = worn {
            // On a tentacle, on its forearm at the wrist, the way the
            // forearm lies (the hand may bend away from it).
            let model = match &tentacles[h] {
                Some(t) => {
                    let f = t.arm().wrist_frame();
                    let up = hd_sim::tentacle::RADIUS + WATCH_HALF.y - 0.001;
                    Mat4::from_rotation_translation(f.rotation, f.apply(Vec3::Y * up))
                }
                None => Mat4::from_rotation_translation(
                    hand.rotation,
                    hand.apply(level::WRIST + Vec3::Y * WATCH_HALF.y),
                ),
            };
            items.push(Item::new(self.watch, model));
            // On a tentacle, its strap let out to go round it.
            let band = if tentacles[h].is_some() {
                self.tentacle_band
            } else {
                self.watch_band
            };
            items.push(Item::new(band, model));
        } else if !all[ids.watch].hidden && !flying && !apart {
            let model = all[ids.watch].pose.to_mat4();
            items.push(Item::new(self.watch, model));
            items.push(Item::new(self.watch_tabs, model));
        }
        // The tentacles, where the hands were.
        if tentacles.iter().any(Option::is_some) {
            let mut mesh = vp_quest::mesh::Mesh::default();
            for t in tentacles.iter().flatten() {
                let arm = t.arm();
                mesh.append(&meshes::tentacle(
                    &t.at,
                    tentacle_radius,
                    arm.up,
                    hd_sim::tentacle::SUCKERS_FROM - 1,
                ));
                // The suit's sleeve ends at the elbow in a collar.
                let back = (arm.elbow - arm.wrist).normalize_or(Vec3::Z);
                items.push(Item::new(
                    self.suit_cuff,
                    Mat4::from_rotation_translation(
                        Quat::from_rotation_arc(Vec3::Y, back),
                        arm.elbow,
                    ),
                ));
            }
            r.replace(self.tentacles, &mesh)?;
            items.push(fixed(self.tentacles).kept());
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

        // The air: the deck's sparks in the room, pollen out in the fair
        // day (and in the range). None in the shuttle or under the
        // pavilion's glass.
        let indoors = level::in_deck(head) || five;
        let enclosed = level::in_cabin(head) || level::in_atrium(head) || level::in_cafe(head);
        let (mote, thick) = if enclosed {
            ([0; 3], 0.0)
        } else if indoors {
            (DECK_LIGHT, 0.75)
        } else {
            ([255, 236, 170], 0.7)
        };
        if thick > 0.02 {
            items.push(
                Item::new(self.motes, Mat4::IDENTITY)
                    .srgb(mote)
                    .tint(see_through(thick)),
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
                        Speaker::Pilot => [150, 200, 236],
                        Speaker::Clerk => [214, 206, 180],
                        Speaker::Cook => [236, 176, 120],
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
        if let Some(p) = &play.menu {
            let body = p.body();
            let mesh = self.panel(r, MENU, &p.spec(&body))?;
            items.push(Item::new(mesh, p.model()).kept());
        }
        Ok((items, blobs))
    }
}

/// The tentacle's radius at `t` beads from its forearm end.
fn tentacle_radius(t: f32) -> f32 {
    let last = hd_sim::tentacle::BEADS - 1;
    let i = (t.floor() as usize).min(last);
    let j = (i + 1).min(last);
    let u = t - i as f32;
    let r = hd_sim::tentacle::radius;
    r(i) + (r(j) - r(i)) * u
}

/// What of an arc being aimed lies past Deck 7's arch, from the piece
/// that crosses its plane on, and its mark if it comes down in the room:
/// solid, for the pass that draws the range through the arch
/// ([`Stage::portal`] draws nothing see-through).
fn arc_through_arch(aim: &Aim) -> Vec<Part> {
    let plane = meshes::arch_opening()[0].x;
    let inside = |p: &Vec3| p.x < plane;
    let Some(first) = aim.arc.points.iter().position(inside) else {
        return Vec::new();
    };
    let past = Aim {
        hand: aim.hand,
        arc: Arc {
            points: aim.arc.points[first.saturating_sub(1)..].to_vec(),
            landing: aim.arc.landing.filter(|l| inside(&l.at)),
        },
        yaw: aim.yaw,
    };
    let mut parts = scene::teleport_parts(&past);
    for p in &mut parts {
        p.tint.w = 1.0;
    }
    parts
}

/// The light: a fair day, in the land and in the range alike; and from
/// the shuttle on its way down, the land coming up through haze that
/// thins as it nears.
pub fn light(play: &Play) -> Light {
    let high = play.game.descent().map_or(0.0, |o| {
        (o.length() / DESCENT_FROM.length()).clamp(0.0, 1.0)
    });
    // Deck 5's program: space, airless and black, a hard low sun, the
    // bay's lamps for what the sun misses.
    if level::in_deck5(play.head.position) {
        return Light {
            sun: crate::mine_bay::sun(),
            sun_color: Vec3::new(1.5, 1.45, 1.38),
            exposure: 0.62,
            zenith: Vec3::new(0.004, 0.005, 0.01),
            horizon: Vec3::new(0.004, 0.005, 0.009),
            fog: 0.0,
            ground: Vec3::new(0.6, 0.5, 0.4),
            wind: 0.0,
        };
    }
    Light {
        sun: Vec3::new(0.45, 0.8, 0.35).normalize(),
        sun_color: Vec3::new(1.95, 1.8, 1.55),
        exposure: 0.62,
        zenith: Vec3::new(0.26, 0.46, 0.74),
        horizon: Vec3::new(0.72, 0.82, 0.78),
        // A little haze aloft, and no more: the way down is the one
        // time the whole place is seen at once.
        fog: if play.in_program() { 0.0054 } else { 0.0042 } + 0.001 * high,
        ground: Vec3::new(0.2, 0.26, 0.16),
        // A breeze.
        wind: 0.12,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vp_sim::teleport::Landing;

    fn aim(points: Vec<Vec3>, landing: Option<Vec3>) -> Aim {
        Aim {
            hand: 0,
            arc: Arc {
                points,
                landing: landing.map(|at| Landing {
                    at,
                    normal: Vec3::Y,
                    refusal: None,
                }),
            },
            yaw: 0.0,
        }
    }

    #[test]
    fn an_arc_past_the_arch_is_drawn_with_what_shows_through_it() {
        let x = meshes::arch_opening()[0].x;
        let p = |dx: f32, y: f32| Vec3::new(x + dx, y, 1.0);
        // From outside, across the plane, down to the room's floor: the
        // piece that crosses, the two past it, and the mark, all solid.
        let through = aim(
            vec![
                p(1.0, 1.2),
                p(0.5, 1.3),
                p(0.1, 1.2),
                p(-0.3, 0.9),
                p(-0.7, 0.4),
                p(-1.0, 0.0),
            ],
            Some(p(-1.0, 0.0)),
        );
        let parts = arc_through_arch(&through);
        assert_eq!(parts.len(), 4);
        assert!(parts.iter().all(|part| part.tint.w >= 1.0));
        assert_eq!(parts.last().map(|m| m.shape), Some(Shape::TeleportMark));
        // One that comes down short of the arch is the atrium's alone.
        let short = aim(
            vec![p(1.0, 1.2), p(0.6, 0.6), p(0.4, 0.0)],
            Some(p(0.4, 0.0)),
        );
        assert!(arc_through_arch(&short).is_empty());
    }
}
