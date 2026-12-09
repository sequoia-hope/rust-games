//! The scene on the GPU: every mesh uploaded once, and each frame's parts
//! (`scene`) turned into the renderer's items.

use crate::char_mesh;
use crate::mesh;
use crate::render::{Item, MeshId, Renderer};
use crate::scene::{Part, Shape};
use crate::text::{self, DEFAULT_CAP_HEIGHT, PanelSpec};

/// Cap height of the wrist guide's text, m: about 3 cm per metre at 0.4 m.
pub const WRIST_CAP_HEIGHT: f32 = 0.012;
/// The wrist guide's width and height, m.
pub const WRIST_GUIDE_SIZE: (f32, f32) = (0.34, 0.20);

pub struct Scene {
    ids: Vec<(Shape, MeshId)>,
    /// The ink revision on the GPU.
    ink_rev: Option<u64>,
    /// Cached panel text keys so dynamic panels only re-upload on change.
    panel_keys: [String; 10],
}

impl Scene {
    /// The playground's scene.
    pub fn new(r: &mut Renderer) -> Result<Scene, String> {
        Self::build(r, None)
    }

    /// The scene of a game with a level of its own: `statics` is its fixed
    /// pieces (`mesh::pieces_mesh`), drawn as [`Shape::Statics`]; the
    /// playground's room, its story areas and their weather stay empty.
    /// The props, hands, marks and panels are the playground's.
    pub fn for_level(r: &mut Renderer, statics: &mesh::Mesh) -> Result<Scene, String> {
        Self::build(r, Some(statics))
    }

    fn build(r: &mut Renderer, level: Option<&mesh::Mesh>) -> Result<Scene, String> {
        let p = mesh::props();
        let own = level.is_none();
        let or_empty = |m: fn() -> mesh::Mesh| if own { m() } else { mesh::Mesh::default() };
        let all = [
            (Shape::Statics, level.cloned().unwrap_or_else(mesh::statics)),
            (Shape::BowStatics, or_empty(mesh::bow_statics)),
            (Shape::GunStatics, or_empty(mesh::gun_statics)),
            (Shape::Ring, or_empty(mesh::ring)),
            (Shape::Holes, or_empty(mesh::holes)),
            (Shape::Lamp, mesh::lamp()),
            (Shape::Cap, mesh::cap()),
            (Shape::Bottle, p.bottle),
            (Shape::Can, p.can),
            (Shape::Crushed, p.crushed),
            (Shape::Cube, p.cube),
            (Shape::Ball, p.ball),
            (Shape::Bucket, p.bucket),
            (Shape::Lens, p.lens),
            (Shape::Orb, p.orb),
            (Shape::Marker, p.marker),
            (Shape::MarkerEnds, p.marker_ends),
            (Shape::Eraser, p.eraser),
            (Shape::Ink, mesh::Mesh::default()),
            (Shape::TeleportMark, mesh::teleport_mark()),
            (
                Shape::Gauge,
                mesh::Mesh::cuboid(glam::Vec3::ONE).painted([255; 3], mesh::Look::Glow),
            ),
            (Shape::Segment, mesh::segment()),
            (Shape::HandPart, mesh::hand_part()),
            (Shape::Beam, mesh::beam()),
            (Shape::MarenTorso, char_mesh::maren_torso()),
            (Shape::MarenHead, char_mesh::maren_head()),
            (Shape::MarenArm, char_mesh::maren_arm()),
            (Shape::TinkerTorso, char_mesh::tinker_torso()),
            (Shape::TinkerHead, char_mesh::tinker_head()),
            (Shape::TinkerArm, char_mesh::tinker_arm()),
            (Shape::Flame, char_mesh::flame_mesh()),
            (Shape::Drone, char_mesh::drone_mesh()),
            (Shape::Carrier, char_mesh::carrier_mesh()),
            (Shape::WeakPoint, char_mesh::weak_point_mesh()),
            (Shape::StunOrb, char_mesh::stun_orb_mesh()),
            (Shape::WristShield, char_mesh::wrist_shield_mesh()),
            (Shape::Glider, char_mesh::glider_mesh()),
            (
                Shape::Snow(0),
                or_empty(|| crate::env_mesh::snow_mesh(700, 0x5A0F_1A4E)),
            ),
            (
                Shape::Snow(1),
                or_empty(|| crate::env_mesh::snow_mesh(900, 0x5A0F_2B5F)),
            ),
            (Shape::StormWall, or_empty(crate::env_mesh::storm_wall_mesh)),
            (
                Shape::StripLights,
                or_empty(crate::env_mesh::strip_lights_mesh),
            ),
            (Shape::Lanterns, or_empty(crate::env_mesh::lantern_mesh)),
            (Shape::PortalArch, char_mesh::portal_arch_mesh()),
            (Shape::Smoke, mesh::Mesh::default()),
            (Shape::Panel(0), mesh::Mesh::default()),
            (Shape::Panel(1), mesh::Mesh::default()),
            (Shape::Panel(2), mesh::Mesh::default()),
            (Shape::Panel(3), mesh::Mesh::default()),
            (Shape::Panel(4), mesh::Mesh::default()),
            (Shape::Panel(5), mesh::Mesh::default()),
            (Shape::Panel(6), mesh::Mesh::default()),
            (Shape::Panel(7), mesh::Mesh::default()),
            (Shape::Panel(8), mesh::Mesh::default()),
            (Shape::Panel(9), mesh::Mesh::default()),
        ];
        let models = vp_sim::model::MODELS.into_iter().flat_map(|m| {
            [true, false].map(|tinted| (Shape::Model(m, tinted), mesh::model(m, tinted)))
        });
        let mut ids = Vec::new();
        for (s, m) in all.into_iter().chain(models) {
            ids.push((s, r.upload(&m)?));
        }
        Ok(Scene {
            ids,
            ink_rev: None,
            panel_keys: Default::default(),
        })
    }

    /// Rebuilds any 3D UI text panel whose content changed since last frame
    /// (panel 7, the wrist guide, is read from about 0.4 m: small text;
    /// 8 is the subtitle, 9 the menu: `hud`).
    pub fn panels(&mut self, r: &mut Renderer, play: &crate::play::Play) -> Result<(), String> {
        use crate::hud::{SUBTITLE_CAP, SUBTITLE_SIZE, menu_body, menu_spec, subtitle_text};
        use vp_sim::minigame::{CharacterId, MinigameId, MinigameState};
        let sim = &play.sim;

        let chars = sim.character_views();
        let bow = sim.minigame_view(MinigameId::Bow);
        let gun = sim.minigame_view(MinigameId::Gun);

        let format_objectives = |objs: &[vp_sim::minigame::Objective]| -> String {
            objs.iter()
                .map(|o| format!("[{}] {}", if o.done { "X" } else { " " }, o.label))
                .collect::<Vec<_>>()
                .join("\n")
        };

        let maren_line = chars
            .iter()
            .find(|c| c.id == CharacterId::Maren)
            .and_then(|c| c.line)
            .unwrap_or(sim.guide(MinigameId::Bow).how);
        let tinker_line = chars
            .iter()
            .find(|c| c.id == CharacterId::Tinker7)
            .and_then(|c| c.line)
            .unwrap_or(sim.guide(MinigameId::Gun).how);

        let bow_status = match bow.state {
            MinigameState::Idle => "READY",
            MinigameState::Intro => "BRIEFING",
            MinigameState::Playing => "ACTIVE",
            MinigameState::Won => "GLIDER DOWN!",
            MinigameState::Lost => "PASS CLOSED",
        };
        // The storm's bar while a run is played: what is left of it.
        let storm = sim.storm_left().map_or(String::new(), |left| {
            let total = sim.tuning.storm_secs.max(1.0);
            let bars = ((left / total) * 10.0).ceil().clamp(0.0, 10.0) as usize;
            let secs = left.ceil() as u32;
            format!(
                "STORM {}{} {}:{:02} | ",
                "|".repeat(bars),
                ".".repeat(10 - bars),
                secs / 60,
                secs % 60
            )
        });
        let gun_status = if gun.stunned {
            "SHIELD REBOOTING"
        } else {
            match gun.state {
                MinigameState::Idle => "READY",
                MinigameState::Intro => "BRIEFING",
                MinigameState::Playing => "ACTIVE",
                MinigameState::Won => "DEPOT CLEAR!",
                MinigameState::Lost => "OFFLINE",
            }
        };

        let specs = [
            (
                "MAREN - RIDGE KEEPER",
                maren_line.to_string(),
                "Tap Maren to hear the next step again".to_string(),
                1.95f32,
                0.92f32,
                [245u8, 165, 62],
            ),
            (
                "BEACON RIDGE - OBJECTIVES",
                format_objectives(&bow.objectives),
                format!(
                    "{storm}{bow_status} | SCORE: {} | BEST: {}",
                    bow.score, bow.best_score
                ),
                2.05,
                1.25,
                [245, 165, 62],
            ),
            (
                "TINKER-7 - DEPOT BOT",
                tinker_line.to_string(),
                "Tap Tinker-7 to hear the next step again".to_string(),
                1.95,
                0.92,
                [72, 200, 235],
            ),
            (
                "RELAY DEPOT - OBJECTIVES",
                format_objectives(&gun.objectives),
                format!(
                    "{gun_status} | W{} | SH {}/{} | SC {} | HI {}",
                    gun.wave, gun.shield, gun.max_shield, gun.score, gun.best_score
                ),
                2.25,
                1.30,
                [72, 200, 235],
            ),
            (
                "MINIGAME PORTALS",
                "LEFT: BEACON RIDGE (BOW & FIRE/ROPE)\nRIGHT: RELAY DEPOT (PISTOL & DRONES)"
                    .to_string(),
                "Press a pedestal button or step into a portal".to_string(),
                2.40,
                0.96,
                [140, 205, 255],
            ),
        ];

        let exit_sign = (
            "BACK TO HUB",
            "Walk through this door to leave the game.".to_string(),
            String::new(),
            1.30f32,
            0.62f32,
            [150u8, 235, 170],
        );
        let here = sim.minigame_here();
        let guide = here.map(|id| (id, sim.guide(id)));
        let wrist_title = guide.map_or(String::new(), |(_, g)| g.step.to_uppercase());
        let wrist = (
            wrist_title.as_str(),
            guide.map_or(String::new(), |(_, g)| g.how.to_string()),
            String::new(),
            WRIST_GUIDE_SIZE.0,
            WRIST_GUIDE_SIZE.1,
            match here {
                Some(MinigameId::Gun) => [72u8, 200, 235],
                _ => [245, 165, 62],
            },
        );
        let (sub_title, sub_body) = subtitle_text(sim).unwrap_or_default();
        let subtitle = (
            sub_title.as_str(),
            sub_body.to_string(),
            String::new(),
            SUBTITLE_SIZE.0,
            SUBTITLE_SIZE.1,
            match sim.dialogue_line().map(|l| l.speaker) {
                Some(CharacterId::Tinker7) => [72u8, 200, 235],
                _ => [245, 165, 62],
            },
        );
        let menu_text = play
            .menu
            .as_ref()
            .map_or(String::new(), |m| menu_body(&m.items));
        let ms = menu_spec(&menu_text);
        let menu = (
            ms.title,
            menu_text.clone(),
            String::new(),
            ms.width,
            ms.height,
            ms.accent,
        );
        let caps = [
            DEFAULT_CAP_HEIGHT,
            DEFAULT_CAP_HEIGHT,
            DEFAULT_CAP_HEIGHT,
            DEFAULT_CAP_HEIGHT,
            DEFAULT_CAP_HEIGHT,
            DEFAULT_CAP_HEIGHT,
            DEFAULT_CAP_HEIGHT,
            WRIST_CAP_HEIGHT,
            SUBTITLE_CAP,
            ms.cap_height,
        ];
        let specs = specs
            .into_iter()
            .chain([exit_sign.clone(), exit_sign, wrist, subtitle, menu]);
        for (idx, (title, body, footer, width, height, accent)) in specs.enumerate() {
            let key = format!("{title}\n{body}\n{footer}");
            if self.panel_keys[idx] != key {
                let mesh = text::build_panel_mesh(&PanelSpec {
                    title,
                    body: &body,
                    footer: &footer,
                    width,
                    height,
                    cap_height: caps[idx],
                    accent,
                    bg: [22, 26, 34],
                });
                r.replace(self.id(Shape::Panel(idx)), &mesh)?;
                self.panel_keys[idx] = key;
            }
        }
        Ok(())
    }

    /// Puts the whiteboard's ink on the GPU if it changed since the last
    /// time (`rev`: `Sim::ink_rev`).
    pub fn ink(
        &mut self,
        r: &mut Renderer,
        strokes: &[vp_sim::Stroke],
        rev: u64,
    ) -> Result<(), String> {
        if self.ink_rev != Some(rev) {
            r.replace(self.id(Shape::Ink), &mesh::ink(strokes))?;
            self.ink_rev = Some(rev);
        }
        Ok(())
    }

    /// Rebuilds the dynamic camera-facing beacon smoke billboard mesh when at
    /// least one Beacon Ridge signal beacon is lit, returning a single batched
    /// [`Part`] (`<= 1` draw call total, `None` when no beacon is lit).
    pub fn smoke(
        &mut self,
        r: &mut Renderer,
        sim: &vp_sim::Sim,
        eye_pos: glam::Vec3,
        time: f32,
    ) -> Result<Option<Part>, String> {
        let mesh = crate::env_mesh::beacon_smoke_mesh(&sim.flame_views(), eye_pos, time);
        if mesh.indices.is_empty() {
            return Ok(None);
        }
        r.replace(self.id(Shape::Smoke), &mesh)?;
        Ok(Some(crate::scene::smoke_part()))
    }

    fn id(&self, s: Shape) -> MeshId {
        self.ids
            .iter()
            .find(|(k, _)| *k == s)
            .map(|(_, id)| *id)
            .expect("every shape is uploaded")
    }

    /// The renderer's items for a frame's parts.
    pub fn items(&self, parts: &[Part]) -> Vec<Item> {
        parts
            .iter()
            .map(|p| {
                let mut it = Item::new(self.id(p.shape), p.model)
                    .srgb(p.srgb)
                    .tint(p.tint);
                if p.keep {
                    it = it.kept();
                }
                if let Some(c) = p.cull_pos {
                    it = it.cull_at(c);
                }
                it
            })
            .collect()
    }
}
