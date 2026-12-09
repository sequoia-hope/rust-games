//! A frame of the game on the GPU: the playground's scene for the level,
//! the props and the hands, and this game's own meshes over it.

use glam::{Mat4, Vec3, Vec4};
use hd_sim::Beat;
use hd_sim::level::{self, *};
use vp_quest::draw;
use vp_quest::render::{Item, Light, MeshId, Renderer};
use vp_quest::scene::{self, Part, Shape};
use vp_quest::text::{PanelSpec, build_panel_mesh};
use vp_sim::facing;

use crate::hud::{SUBTITLE_CAP, SUBTITLE_SIZE, WRIST_CAP, WRIST_SIZE};
use crate::meshes::{self, DECK_LIGHT};
use crate::play::Play;

/// The panels whose text changes: each is rebuilt when its text does.
const SUBTITLE: usize = 0;
const WRIST: usize = 1;
const MENU: usize = 2;
const FORM: usize = 3;

const ROPE: [u8; 3] = [196, 158, 96];
const KNOT: [u8; 3] = [235, 190, 80];
const HOVER: [u8; 3] = [70, 150, 170];
const RAY_ON: [u8; 3] = [150, 240, 250];
const RAY_IDLE: [u8; 3] = [120, 130, 150];
/// The deck's lights on emergency power.
const EMERGENCY: [u8; 3] = [255, 70, 40];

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
        let (sim_parts, blobs) = scene::sim_parts(
            &sim.prop_views(),
            &sim.hand_views(),
            &sim.button_views(),
            play.head.position,
            play.time,
        );
        let mut parts = vec![Part::new(Shape::Statics, Mat4::IDENTITY, [255; 3])];
        parts.extend(sim_parts);
        parts.extend(scene::impact_parts(&sim.impact_views()));
        for rope in sim.rope_views() {
            for w in rope.points.windows(2) {
                parts.extend(scene::line(w[0], w[1], 0.008, Shape::Segment, ROPE));
            }
            if let Some(tail) = rope.tail {
                let mut knot = Part::new(
                    Shape::Ball,
                    Mat4::from_translation(tail) * Mat4::from_scale(Vec3::splat(1.1)),
                    KNOT,
                );
                knot.keep = true;
                parts.push(knot);
            }
        }
        if let Some(aim) = &play.aim {
            parts.extend(scene::teleport_parts(aim));
        }
        if let Some(at) = play.marker() {
            parts.extend(scene::objective_marker_parts(
                at,
                play.head.position,
                play.time,
            ));
        }
        // The panel being pointed at: its row's highlight, the hands' rays.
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
        let mut grid = Item::new(self.grid, Mat4::IDENTITY).srgb(deck_color);
        grid.color *= deck_level;
        items.push(grid);
        if g.beat() == Beat::Haul {
            let mut pad = Item::new(self.pad, Mat4::IDENTITY).srgb(DECK_LIGHT);
            pad.color *= 0.9 + 0.4 * (play.time * 3.0).sin();
            items.push(pad);
        }
        let figure = |mesh, at: Vec3, yaw: f32| {
            Item::new(mesh, Mat4::from_rotation_translation(facing(yaw), at))
        };
        // Ines: turned to whoever is looking, bobbing as she calls.
        let ines = g.surveyor();
        let to = play.head.position - ines.at;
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

        // The see-through things, far to near enough: water, the threshold,
        // the guide, what the deck makes and unmakes.
        let water_tone = Vec3::splat(1.0 - 0.45 * play.storm);
        let mut water = |lo: glam::Vec2, hi: glam::Vec2, y: f32| {
            let mid = 0.5 * (lo + hi);
            let size = hi - lo;
            let mut it = Item::new(
                self.water,
                Mat4::from_translation(Vec3::new(mid.x, y, mid.y))
                    * Mat4::from_scale(Vec3::new(size.x, 1.0, size.y)),
            )
            .tint(Vec4::new(0.0, 0.0, 0.0, 0.8))
            .cull_at(play.head.position);
            it.color = water_tone;
            items.push(it);
        };
        water(
            glam::Vec2::new(RIVER_X.0, -90.0),
            glam::Vec2::new(RIVER_X.1, 90.0),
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
        if deck_level > 0.02 && (g.power() || dark < 5.0) {
            let alpha = 0.30 * deck_level;
            items.push(
                Item::new(self.curtain, Mat4::IDENTITY)
                    .srgb(DECK_LIGHT)
                    .tint(Vec4::new(0.0, 0.0, 0.0, alpha)),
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
                .tint(Vec4::new(0.0, 0.0, 0.0, guide.presence.min(0.999)));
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
                .tint(Vec4::new(0.0, 0.0, 0.0, 0.7 * (1.0 - t))),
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
                .tint(Vec4::new(0.0, 0.0, 0.0, fade)),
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
                    .tint(Vec4::new(0.0, 0.0, 0.0, 0.85 * (1.0 - t))),
                );
            }
        }

        // The air: the deck's sparks inside it while it has power, pollen
        // out in the fair day, rain as the storm comes over.
        let indoors = level::in_deck(play.head.position);
        let storm = play.storm.clamp(0.0, 1.0);
        let (mote, thick) = if indoors {
            (DECK_LIGHT, if g.power() { 0.75 } else { 0.0 })
        } else {
            ([255, 236, 170], 0.7 * (1.0 - 2.5 * storm).max(0.0))
        };
        if thick > 0.02 {
            items.push(
                Item::new(self.motes, Mat4::IDENTITY)
                    .srgb(mote)
                    .tint(Vec4::new(0.0, 0.0, 0.0, thick)),
            );
        }
        // Rain is drawn round the eye: under a roof there is none to
        // draw (and none falls through the roof).
        let dry = indoors || level::under_roof(play.head.position);
        if !dry && storm > 0.08 {
            items.push(Item::new(self.rain, Mat4::IDENTITY).tint(Vec4::new(
                0.0,
                0.0,
                0.0,
                ((storm - 0.08) * 1.8).min(0.999),
            )));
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
                    footer: "",
                    width: SUBTITLE_SIZE.0,
                    height: SUBTITLE_SIZE.1,
                    cap_height: SUBTITLE_CAP,
                    accent: match saying.line.speaker {
                        hd_sim::lines::Speaker::Guide => DECK_LIGHT,
                        hd_sim::lines::Speaker::Surveyor => [226, 190, 120],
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
/// rises (`Play::storm`).
pub fn light(play: &Play) -> Light {
    let s = play.storm.clamp(0.0, 1.0);
    let mix = |a: [f32; 3], b: [f32; 3]| Vec3::from(a).lerp(Vec3::from(b), s);
    Light {
        sun: Vec3::new(0.45, 0.8, 0.35).normalize(),
        sun_color: mix([1.95, 1.8, 1.55], [0.5, 0.56, 0.68]),
        exposure: 0.62 - 0.06 * s,
        zenith: mix([0.26, 0.46, 0.74], [0.07, 0.09, 0.13]),
        horizon: mix([0.72, 0.82, 0.78], [0.26, 0.3, 0.33]),
        fog: 0.009 + 0.022 * s,
        ground: mix([0.2, 0.26, 0.16], [0.09, 0.11, 0.1]),
        // A breeze on the fair day; the storm's wind as it comes.
        wind: 0.12 + 0.88 * s,
    }
}
