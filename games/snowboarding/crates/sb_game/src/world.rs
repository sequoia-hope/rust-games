//! The course drawn: the snow in chunks (frustum-culled), the sky dome, the
//! valley floor and the far peaks, the trees, rocks, flags, kicker markings
//! and the start and finish gates, and each course's light: sun, ambient,
//! fog and sky colours.
//!
//! The snow's mesh samples `sb_sim`'s height function at the course's own
//! rows and columns, so what is drawn is what the riders ride on.

use crate::Setup;
use crate::camera::MainCamera;
use crate::meshes::{MeshBuilder, mix, rgb};
use crate::quality::{Quality, Tier};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilitySystems;
use bevy::light::{
    CascadeShadowConfigBuilder, DirectionalLightShadowMap, GlobalAmbientLight, NotShadowCaster,
};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use sb_sim::course::{Course, CourseId, Marker, Obstacle, ObstacleKind, PIPE_COPING};
use sb_sim::noise::{fbm, hash, unit};
use std::sync::Arc;

pub fn plugin(app: &mut App) {
    app.init_resource::<Built>()
        .add_systems(Update, ensure_world)
        .add_systems(
            PostUpdate,
            (
                follow_sky,
                (snow_lod, forest_lod)
                    .after(crate::camera::drive_camera)
                    .before(VisibilitySystems::VisibilityPropagate),
            ),
        );
}

/// Everything spawned for the current course.
#[derive(Component)]
pub struct CourseEntity;

#[derive(Component)]
pub struct SkyDome;

#[derive(Component)]
pub struct Sun;

/// The course on screen, how it looks, and the quality tier it was built
/// for (the tier decides the snow's levels of detail, its lighting and the
/// shadows: `crate::quality`).
#[derive(Resource, Default)]
pub struct Built {
    pub course: Option<Arc<Course>>,
    pub look: Option<Look>,
    pub tier: Option<Tier>,
}

/// One chunk of the snow at one level of detail: 0 every row and column,
/// 1 every second, 2 every fourth. Only the level its distance from the
/// camera asks for is drawn ([`snow_lod`]). The distance is to the
/// course's centre line through the chunk, `a` to `b`: a chunk reaches
/// hundreds of metres up the valley's walls, so its own middle says little
/// of how near the piste in it is.
#[derive(Component)]
pub struct SnowLod {
    pub level: u8,
    a: Vec3,
    b: Vec3,
}

/// The sun and the sky's light worked out once per vertex, for the tier
/// that draws the snow, the peaks and the valley floor unlit: what Bevy's
/// shader gives a rough white surface in the open (its Lambert term for
/// the sun, its ambient term for the sky), less the sun's glint and the
/// shadows. Nothing moves the sun, so nothing is lost by not asking again
/// every pixel of every frame.
#[derive(Clone, Copy, Debug)]
pub struct Bake {
    sun_dir: Vec3,
    sun: Vec3,
    ambient: Vec3,
}

impl Bake {
    pub fn new(look: &Look) -> Bake {
        // The camera's exposure (Bevy's default, EV100 9.7), which scales
        // the lights' physical units to the picture's.
        let exposure = 1.0 / (2f32.powf(9.7) * 1.2);
        let lin = |c: [f32; 3]| {
            let c = c3(c).to_linear();
            Vec3::new(c.red, c.green, c.blue)
        };
        Bake {
            sun_dir: look.sun_dir,
            sun: lin(look.sun_color) * look.sun_lux * exposure / std::f32::consts::PI,
            // Bevy's ambient term for a fully rough surface: 0.452 of the
            // albedo (its environment BRDF fit).
            ambient: lin(look.ambient) * look.ambient_brightness * exposure * 0.452,
        }
    }

    /// The light on a surface facing `n`, to multiply its colour by.
    pub fn light(&self, n: Vec3) -> Vec3 {
        self.ambient + self.sun * n.dot(self.sun_dir).max(0.0)
    }

    pub fn shade(&self, c: [f32; 4], n: Vec3) -> [f32; 4] {
        let l = self.light(n);
        [c[0] * l.x, c[1] * l.y, c[2] * l.z, c[3]]
    }
}

/// A course's light and colour.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub sky_top: [f32; 3],
    pub sky_horizon: [f32; 3],
    pub sky_below: [f32; 3],
    /// Toward the sun.
    pub sun_dir: Vec3,
    pub sun_color: [f32; 3],
    pub sun_lux: f32,
    pub ambient: [f32; 3],
    pub ambient_brightness: f32,
    pub fog: [f32; 3],
    pub fog_start: f32,
    pub fog_end: f32,
    pub snow: [f32; 3],
    /// Falling snow, 0 .. 1.
    pub snowfall: f32,
}

pub fn look(id: CourseId) -> Look {
    match id {
        CourseId::Crystal => Look {
            sky_top: [0.12, 0.36, 0.82],
            sky_horizon: [0.68, 0.84, 0.98],
            sky_below: [0.82, 0.88, 0.95],
            sun_dir: Vec3::new(-0.45, 0.62, 0.55).normalize(),
            sun_color: [1.0, 0.97, 0.92],
            sun_lux: 5400.0,
            ambient: [0.62, 0.74, 1.0],
            ambient_brightness: 770.0,
            fog: [0.74, 0.85, 0.97],
            fog_start: 300.0,
            fog_end: 2600.0,
            snow: [0.97, 0.98, 1.0],
            snowfall: 0.0,
        },
        CourseId::Timber => Look {
            sky_top: [0.22, 0.32, 0.62],
            sky_horizon: [0.98, 0.76, 0.56],
            sky_below: [0.86, 0.74, 0.7],
            sun_dir: Vec3::new(0.75, 0.3, -0.35).normalize(),
            sun_color: [1.0, 0.8, 0.58],
            sun_lux: 4800.0,
            ambient: [0.55, 0.6, 0.9],
            ambient_brightness: 605.0,
            fog: [0.9, 0.77, 0.7],
            fog_start: 200.0,
            fog_end: 2000.0,
            snow: [1.0, 0.98, 0.96],
            snowfall: 0.25,
        },
        CourseId::Avalanche => Look {
            sky_top: [0.42, 0.48, 0.58],
            sky_horizon: [0.8, 0.83, 0.88],
            sky_below: [0.8, 0.83, 0.88],
            sun_dir: Vec3::new(0.2, 0.75, 0.6).normalize(),
            sun_color: [0.92, 0.94, 1.0],
            sun_lux: 2700.0,
            ambient: [0.75, 0.8, 0.9],
            ambient_brightness: 1430.0,
            fog: [0.8, 0.83, 0.88],
            fog_start: 60.0,
            fog_end: 900.0,
            snow: [0.95, 0.96, 0.98],
            snowfall: 1.0,
        },
        CourseId::Pipe => Look {
            sky_top: [0.1, 0.1, 0.32],
            sky_horizon: [0.95, 0.5, 0.42],
            sky_below: [0.5, 0.36, 0.5],
            sun_dir: Vec3::new(-0.6, 0.22, -0.6).normalize(),
            sun_color: [1.0, 0.62, 0.45],
            sun_lux: 4200.0,
            ambient: [0.55, 0.5, 0.95],
            ambient_brightness: 715.0,
            fog: [0.7, 0.48, 0.55],
            fog_start: 220.0,
            fog_end: 2200.0,
            snow: [1.0, 0.97, 0.98],
            snowfall: 0.0,
        },
    }
}

fn c3(c: [f32; 3]) -> Color {
    Color::srgb(c[0], c[1], c[2])
}

/// Rebuilds the scene when the wanted course changes, or the quality tier
/// it is drawn at.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn ensure_world(
    mut commands: Commands,
    setup: Res<Setup>,
    quality: Res<Quality>,
    mut shadow_map: ResMut<DirectionalLightShadowMap>,
    mut built: ResMut<Built>,
    old: Query<Entity, Or<(With<CourseEntity>, With<NearObstacle>)>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut clear: ResMut<ClearColor>,
    mut fogs: Query<&mut DistanceFog>,
) {
    let tier = quality.tier;
    let same_course = built.course.as_ref().is_some_and(|c| c.id == setup.course);
    if same_course && built.tier == Some(tier) {
        return;
    }
    for e in &old {
        commands.entity(e).despawn();
    }
    // The same course at another tier: only its drawing is made again.
    let course = match &built.course {
        Some(c) if same_course => c.clone(),
        _ => Arc::new(Course::new(setup.course)),
    };
    let look = look(setup.course);
    if let Some(sh) = tier.shadows()
        && shadow_map.size != sh.size
    {
        shadow_map.size = sh.size;
    }
    build(
        &mut commands,
        &course,
        &look,
        tier,
        &mut meshes,
        &mut materials,
    );
    built.tier = Some(tier);
    ambient.color = c3(look.ambient);
    ambient.brightness = look.ambient_brightness;
    clear.0 = c3(look.sky_horizon);
    for mut f in &mut fogs {
        apply_fog(&mut f, &look);
    }
    built.course = Some(course);
    built.look = Some(look);
}

pub fn apply_fog(f: &mut DistanceFog, look: &Look) {
    f.color = c3(look.fog);
    f.directional_light_color = c3(look.sun_color).with_alpha(0.35);
    f.directional_light_exponent = 18.0;
    f.falloff = FogFalloff::Linear {
        start: look.fog_start,
        end: look.fog_end,
    };
}

fn build(
    commands: &mut Commands,
    course: &Course,
    look: &Look,
    tier: Tier,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let bake = tier.baked().then(|| Bake::new(look));
    // Lit when built: drawn as its vertex colours, under the fog.
    let baked_mat = bake.map(|_| {
        materials.add(StandardMaterial {
            base_color: Color::WHITE,
            unlit: true,
            ..default()
        })
    });
    let snow_mat = baked_mat.clone().unwrap_or_else(|| {
        materials.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.62,
            reflectance: 0.28,
            ..default()
        })
    });
    let solid = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.85,
        reflectance: 0.15,
        ..default()
    });
    let shiny = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.35,
        ..default()
    });

    // The sun.
    commands.spawn((
        CourseEntity,
        Sun,
        DirectionalLight {
            color: c3(look.sun_color),
            illuminance: look.sun_lux,
            shadow_maps_enabled: tier.shadows().is_some(),
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: if cfg!(sb_webgl2) { 1 } else { 2 },
            minimum_distance: 0.5,
            maximum_distance: {
                let backend: f32 = if cfg!(sb_webgl2) { 60.0 } else { 140.0 };
                tier.shadows()
                    .and_then(|s| s.distance)
                    .map_or(backend, |d| d.min(backend))
            },
            first_cascade_far_bound: 22.0,
            overlap_proportion: 0.25,
        }
        .build(),
        Transform::from_translation(look.sun_dir * 100.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // The snow, in chunks of rows.
    let rows = course.mesh_rows();
    let cols = course.mesh_columns();
    let stretches = stretches(&rows);
    for &(r0, r1) in &chunks(rows.len()) {
        let grid = SnowGrid::new(course, look, &rows[r0..=r1], &cols, bake.as_ref());
        if tier.snow_lod().is_none() {
            commands.spawn((
                CourseEntity,
                Mesh3d(meshes.add(grid.mesh(1, false))),
                MeshMaterial3d(snow_mat.clone()),
            ));
        } else {
            let a = course.frame(rows[r0]).center;
            let b = course.frame(rows[r1]).center;
            for level in 0..3u8 {
                let mut e = commands.spawn((
                    CourseEntity,
                    SnowLod { level, a, b },
                    Mesh3d(meshes.add(grid.mesh(1 << level, true))),
                    MeshMaterial3d(snow_mat.clone()),
                    // Until the first look at where the camera is.
                    Visibility::Hidden,
                ));
                // Shadows fall only near the camera, where the snow is
                // at its finest.
                if level > 0 {
                    e.insert(NotShadowCaster);
                }
            }
        }
    }

    // The valley floor below the bottom and the peaks around.
    spawn_scenery(
        commands,
        course,
        look,
        meshes,
        baked_mat.clone().unwrap_or_else(|| solid.clone()),
        bake.as_ref(),
    );

    // The sky.
    let sky = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        fog_enabled: false,
        cull_mode: None,
        ..default()
    });
    commands.spawn((
        CourseEntity,
        SkyDome,
        Mesh3d(meshes.add(sky_mesh(look))),
        MeshMaterial3d(sky),
        NotShadowCaster,
        Transform::default(),
        bevy::camera::visibility::NoFrustumCulling,
    ));

    // Trees, rocks and the course's flags: each its own, or (the tiers
    // with a tree range) only those near the camera, as it comes by.
    let kit = Stand {
        trees: (0..3).map(|v| meshes.add(tree_mesh(v))).collect(),
        rocks: (0..4)
            .map(|v| meshes.add(rock_builder(v).build()))
            .collect(),
        flags: [
            meshes.add(flag_mesh(rgb(0.95, 0.25, 0.15))),
            meshes.add(flag_mesh(rgb(0.15, 0.4, 0.95))),
        ],
        solid: solid.clone(),
        shiny: shiny.clone(),
    };
    if tier.tree_range().is_none() {
        for o in &course.obstacles {
            kit.spawn_obstacle(commands, course, o, CourseEntity);
        }
        for m in &course.markers {
            kit.spawn_flag(commands, course, m, CourseEntity);
        }
    } else {
        // Past the range a stretch's trees and rocks are one mesh, each
        // tree two cones on a stick ([`far_tree`]), lit like the rest.
        let far_trees: Vec<MeshBuilder> = (0..3).map(far_tree).collect();
        let rocks: Vec<MeshBuilder> = (0..4).map(rock_builder).collect();
        let far_mat = baked_mat.clone().unwrap_or_else(|| solid.clone());
        for &(s0, s1) in &stretches {
            let far = |o: &Obstacle| match o.kind {
                ObstacleKind::Tree => &far_trees[o.variant as usize % 3],
                ObstacleKind::Rock => &rocks[o.variant as usize % 4],
            };
            let here = || course.obstacles.iter().filter(|o| o.s >= s0 && o.s < s1);
            // Sized once: a mesh grown as it goes leaves the wasm heap,
            // which never shrinks, the size of its largest reallocation.
            let mut b = MeshBuilder::with_capacity(
                here().map(|o| far(o).pos.len()).sum(),
                here().map(|o| far(o).idx.len()).sum(),
            );
            for o in here() {
                b.append(far(o), &obstacle_transform(o));
            }
            if let Some(bake) = &bake {
                b.shade(|c, n| bake.shade(c, n));
            }
            let mut e = commands.spawn((
                CourseEntity,
                Forest {
                    s0,
                    s1,
                    a: course.frame(s0).center,
                    b: course.frame(s1.min(course.length)).center,
                    near: Vec::new(),
                    is_near: false,
                },
                NotShadowCaster,
                Transform::default(),
                Visibility::Inherited,
            ));
            if !b.idx.is_empty() {
                e.insert((
                    Mesh3d(meshes.add(b.build())),
                    MeshMaterial3d(far_mat.clone()),
                ));
            }
        }
    }
    commands.insert_resource(kit);

    // Kicker lips, dyed.
    for k in &course.kickers {
        let f = course.frame(k.s);
        let mut b = MeshBuilder::default();
        let n = 12;
        let dye = rgb(0.1, 0.35, 0.95);
        for i in 0..n {
            let u0 = k.u - k.half_width + 2.0 * k.half_width * i as f32 / n as f32;
            let u1 = k.u - k.half_width + 2.0 * k.half_width * (i + 1) as f32 / n as f32;
            let s = k.s - 0.12;
            let a = course.world(s, u0) + Vec3::Y * 0.03;
            let bb = course.world(s, u1) + Vec3::Y * 0.03;
            let c = course.world(s - 0.7, u1) + Vec3::Y * 0.03;
            let d = course.world(s - 0.7, u0) + Vec3::Y * 0.03;
            b.quad(a, d, c, bb, dye);
        }
        for side in [-1.0, 1.0] {
            let base = course.world(k.s - 0.5, k.u + side * (k.half_width + 1.6));
            b.cone(
                base,
                0.25,
                0.0,
                0.8,
                8,
                rgb(1.0, 0.45, 0.05),
                rgb(1.0, 0.6, 0.2),
                0.0,
                1,
            );
        }
        let _ = f;
        commands.spawn((
            CourseEntity,
            Mesh3d(meshes.add(b.build())),
            MeshMaterial3d(shiny.clone()),
            NotShadowCaster,
        ));
    }

    // The start and finish gates.
    for (s, finish) in [(course.start_s + 1.0, false), (course.finish_s, true)] {
        let f = course.frame(s);
        let hw = if course.pipe_weight(s) > 0.5 {
            PIPE_COPING
        } else {
            course.half_width(s)
        }
        .min(16.0);
        let mesh = gate_mesh(hw, finish);
        let ground = course
            .world(s, 0.0)
            .y
            .min(course.world(s, -hw).y)
            .min(course.world(s, hw).y);
        commands.spawn((
            CourseEntity,
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(shiny.clone()),
            Transform::from_translation(Vec3::new(f.center.x, ground - 0.5, f.center.z))
                .with_rotation(Quat::from_rotation_y(-f.theta)),
        ));
    }
}

/// The snow's chunks: the first and last of each one's rows, 48 rows a
/// chunk, each sharing its last row with the next one's first.
fn chunks(rows: usize) -> Vec<(usize, usize)> {
    const CHUNK: usize = 48;
    let mut out = Vec::new();
    let mut r0 = 0;
    while r0 + 1 < rows {
        let r1 = (r0 + CHUNK).min(rows - 1);
        out.push((r0, r1));
        r0 = r1;
    }
    out
}

/// Each chunk's stretch of the course, from its first row's s up to (not
/// counting) its last row's; the last stretch has no end, and takes what
/// stands at the very bottom.
fn stretches(rows: &[f32]) -> Vec<(f32, f32)> {
    let chunks = chunks(rows.len());
    chunks
        .iter()
        .enumerate()
        .map(|(i, &(r0, r1))| {
            let end = if i + 1 == chunks.len() {
                f32::INFINITY
            } else {
                rows[r1]
            };
            (rows[r0], end)
        })
        .collect()
}

/// One chunk of the snow: the rows given, every column, each vertex's
/// place, normal and colour. The inside of a bend is pulled in short of
/// the centre of curvature, so the ribbon of snow never folds over itself
/// far up the valley walls.
struct SnowGrid {
    nr: usize,
    nc: usize,
    pos: Vec<Vec3>,
    nor: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    /// Columns every level of detail keeps: the pipe's dyed lines.
    keep: Vec<bool>,
}

/// How far a chunk's end rows hang down as a skirt, where chunks of
/// different detail meet: more than the snow can differ between a row
/// drawn at every column and the same row at every fourth.
const SKIRT: f32 = 1.2;

impl SnowGrid {
    fn new(
        course: &Course,
        look: &Look,
        rows: &[f32],
        cols: &[f32],
        bake: Option<&Bake>,
    ) -> SnowGrid {
        let (nr, nc) = (rows.len(), cols.len());
        let mut pos = Vec::with_capacity(nr * nc);
        let mut uu = Vec::with_capacity(nr * nc);
        for &s in rows {
            let f = course.frame(s);
            for &u in cols {
                let u = if f.kappa * u > 0.6 { 0.6 / f.kappa } else { u };
                let p = f.center + f.right * u;
                pos.push(Vec3::new(p.x, course.height(s, u), p.z));
                uu.push(u);
            }
        }
        let at = |r: usize, c: usize| pos[r * nc + c];
        let snow = rgb(look.snow[0], look.snow[1], look.snow[2]);
        let shade = mix(snow, rgb(0.82, 0.88, 0.98), 0.6);
        let rock = rgb(0.34, 0.32, 0.33);
        let rock_dark = rgb(0.22, 0.21, 0.23);
        let mut nor = Vec::with_capacity(nr * nc);
        let mut col = Vec::with_capacity(nr * nc);
        for r in 0..nr {
            for c in 0..nc {
                let du = at(r, (c + 1).min(nc - 1)) - at(r, c.saturating_sub(1));
                let ds = at((r + 1).min(nr - 1), c) - at(r.saturating_sub(1), c);
                // Chunks share their edge rows; at a chunk's edge the step
                // either side is the course's own.
                let ds = if r == 0 || r == nr - 1 {
                    let s = rows[r];
                    let u = uu[r * nc + c];
                    course.world(s + 0.5, u) - course.world(s - 0.5, u)
                } else {
                    ds
                };
                let n = du.cross(ds).normalize_or(Vec3::Y);
                nor.push(<[f32; 3]>::from(n));
                let p = at(r, c);
                let s = rows[r];
                let u = uu[r * nc + c];
                let hw = course.half_width(s);
                let off = (u.abs() - hw).max(0.0);
                // Rock where it is too steep to hold snow, and out on the walls.
                let n1 = fbm(p.x * 0.02, p.z * 0.02, 99, 3);
                let steep = ((0.62 - n.y) * 6.0 + n1 * 1.5 + if off > 60.0 { 0.3 } else { -1.0 })
                    .clamp(0.0, 1.0);
                let wind = fbm(p.x * 0.06, p.z * 0.06, 7, 2) * 0.5 + 0.5;
                let mut cc = mix(
                    snow,
                    shade,
                    wind * 0.35 + if off > 1.0 { 0.15 } else { 0.0 },
                );
                if steep > 0.0 && course.pipe_weight(s) < 0.5 {
                    cc = mix(cc, mix(rock, rock_dark, n1 * 0.5 + 0.5), steep);
                }
                // The pipe's coping and its centre line, dyed.
                let pw = course.pipe_weight(s);
                if pw > 0.5 && ((u.abs() - PIPE_COPING).abs() < 0.3 || u.abs() < 0.12) {
                    cc = rgb(0.15, 0.4, 0.95);
                }
                col.push(bake.map_or(cc, |b| b.shade(cc, n)));
            }
        }
        let piped = rows.iter().any(|&s| course.pipe_weight(s) > 0.5);
        let keep = cols
            .iter()
            .map(|u| piped && ((u.abs() - PIPE_COPING).abs() < 0.3 || u.abs() < 0.12))
            .collect();
        SnowGrid {
            nr,
            nc,
            pos,
            nor,
            col,
            keep,
        }
    }

    /// Every `step`th of `n` indices counted out from `mid`, with both
    /// ends (chunks share their edge rows, and the snow its outer edge at
    /// every level) and whatever `keep` names.
    fn pick(n: usize, mid: usize, step: usize, keep: impl Fn(usize) -> bool) -> Vec<usize> {
        (0..n)
            .filter(|&i| i == 0 || i == n - 1 || i.abs_diff(mid).is_multiple_of(step) || keep(i))
            .collect()
    }

    /// The chunk's mesh at every `step`th row and column. With `skirt`,
    /// its first and last rows also hang down [`SKIRT`], seen from both
    /// sides: a coarser neighbour's edge runs straight where this one
    /// follows the snow, and the skirts close what would show between.
    fn mesh(&self, step: usize, skirt: bool) -> Mesh {
        let rows = Self::pick(self.nr, 0, step, |_| false);
        let cols = Self::pick(self.nc, self.nc / 2, step, |c| self.keep[c]);
        let (nr, nc) = (rows.len(), cols.len());
        let n = nr * nc + if skirt { 2 * nc } else { 0 };
        let mut pos = Vec::with_capacity(n);
        let mut nor = Vec::with_capacity(n);
        let mut col = Vec::with_capacity(n);
        for &r in &rows {
            for &c in &cols {
                let i = r * self.nc + c;
                pos.push(<[f32; 3]>::from(self.pos[i]));
                nor.push(self.nor[i]);
                col.push(self.col[i]);
            }
        }
        let mut idx = Vec::with_capacity((nr - 1) * (nc - 1) * 6 + if skirt { 24 * nc } else { 0 });
        for r in 0..nr - 1 {
            for c in 0..nc - 1 {
                let a = (r * nc + c) as u32;
                let b = a + 1;
                let cc = a + nc as u32;
                let d = cc + 1;
                idx.extend([a, b, d, a, d, cc]);
            }
        }
        if skirt {
            for edge in [0, nr - 1] {
                let low = pos.len() as u32;
                for c in 0..nc {
                    let i = edge * nc + c;
                    pos.push([pos[i][0], pos[i][1] - SKIRT, pos[i][2]]);
                    nor.push(nor[i]);
                    col.push(col[i]);
                }
                for c in 0..nc as u32 - 1 {
                    let a = (edge * nc) as u32 + c;
                    let (b, la, lb) = (a + 1, low + c, low + c + 1);
                    idx.extend([a, b, lb, a, lb, la, a, lb, b, a, la, lb]);
                }
            }
        }
        let mut m = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        );
        // (32-bit indices though 16 would hold a chunk: with 16, the wasm
        // heap ended 11 MB higher on the longest courses, measured with
        // `tools/perf-phone.mjs`.)
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
        m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
        m.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
        m.insert_indices(Indices::U32(idx));
        m
    }
}

/// Shows each chunk of the snow at the level of detail its distance from
/// the camera asks for (`Tier::snow_lod`), and hides its other levels.
/// A chunk's `Visibility` is written only when it changes.
fn snow_lod(
    quality: Res<Quality>,
    cam: Query<&Transform, With<MainCamera>>,
    mut chunks: Query<(&SnowLod, &mut Visibility)>,
) {
    let (Some([near, far]), Ok(cam)) = (quality.tier.snow_lod(), cam.single()) else {
        return;
    };
    let eye = cam.translation;
    for (lod, mut vis) in &mut chunks {
        let ab = lod.b - lod.a;
        let t = ((eye - lod.a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
        let d = eye.distance(lod.a + ab * t);
        let level = if d < near {
            0
        } else if d < far {
            1
        } else {
            2
        };
        let want = if lod.level == level {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != want {
            *vis = want;
        }
    }
}

/// The meshes and materials the trees, rocks and flags are drawn with,
/// kept for the stretches of forest that come into range ([`forest_lod`]).
#[derive(Resource)]
pub struct Stand {
    trees: Vec<Handle<Mesh>>,
    rocks: Vec<Handle<Mesh>>,
    flags: [Handle<Mesh>; 2],
    solid: Handle<StandardMaterial>,
    shiny: Handle<StandardMaterial>,
}

/// Where a tree or a rock stands, turned and sized.
fn obstacle_transform(o: &Obstacle) -> Transform {
    let yaw = unit(hash(o.variant ^ (o.s * 7.0) as u32)) * std::f32::consts::TAU;
    Transform::from_translation(o.pos)
        .with_rotation(Quat::from_rotation_y(yaw))
        .with_scale(Vec3::splat(o.scale))
}

impl Stand {
    fn spawn_obstacle(
        &self,
        commands: &mut Commands,
        course: &Course,
        o: &Obstacle,
        tag: impl Bundle,
    ) -> Entity {
        let mesh = match o.kind {
            ObstacleKind::Tree => self.trees[o.variant as usize % 3].clone(),
            ObstacleKind::Rock => self.rocks[o.variant as usize % 4].clone(),
        };
        let mut e = commands.spawn((
            tag,
            Mesh3d(mesh),
            MeshMaterial3d(self.solid.clone()),
            obstacle_transform(o),
        ));
        // Only what stands by the piste throws a shadow worth drawing.
        if o.u.abs() > course.half_width(o.s) + 12.0 {
            e.insert(NotShadowCaster);
        }
        e.id()
    }

    fn spawn_flag(
        &self,
        commands: &mut Commands,
        course: &Course,
        m: &Marker,
        tag: impl Bundle,
    ) -> Entity {
        let yaw = course.frame(m.s).theta;
        commands
            .spawn((
                tag,
                Mesh3d(self.flags[usize::from(!m.right_side)].clone()),
                MeshMaterial3d(self.shiny.clone()),
                NotShadowCaster,
                Transform::from_translation(m.pos).with_rotation(Quat::from_rotation_y(-yaw)),
            ))
            .id()
    }
}

/// A stretch of the course's trees, rocks and flags, for the tiers that
/// draw each one only near the camera (`Tier::tree_range`). A course has
/// some 2300 trees, and every one drawn as its own thing costs the CPU
/// every frame whether it is in sight or not: on a phone's small cores
/// they were over half the frame. So past the range a stretch is this
/// entity's one mesh of simple trees (and its flags are not drawn: a
/// pole two metres tall, a hundred away); within it, the trees
/// themselves, spawned as the camera comes near and despawned behind it.
#[derive(Component)]
pub struct Forest {
    /// The stretch, s to s.
    s0: f32,
    s1: f32,
    /// The course's centre line at its ends, for the distance.
    a: Vec3,
    b: Vec3,
    /// The trees, rocks and flags out while the stretch is near.
    near: Vec<Entity>,
    is_near: bool,
}

/// One of a near stretch's trees, rocks or flags.
#[derive(Component)]
pub struct NearObstacle;

/// How much farther than the range a stretch stays near, so a camera at
/// the edge does not swap it every frame.
const FOREST_SLACK: f32 = 25.0;

/// Swaps each stretch of forest between its trees and its far mesh as
/// the camera comes and goes.
fn forest_lod(
    mut commands: Commands,
    quality: Res<Quality>,
    built: Res<Built>,
    stand: Option<Res<Stand>>,
    cam: Query<&Transform, With<MainCamera>>,
    mut forests: Query<(&mut Forest, &mut Visibility)>,
) {
    let (Some(range), Some(course), Some(stand), Ok(cam)) = (
        quality.tier.tree_range(),
        &built.course,
        stand,
        cam.single(),
    ) else {
        return;
    };
    let eye = cam.translation;
    for (mut f, mut vis) in &mut forests {
        let ab = f.b - f.a;
        let t = ((eye - f.a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
        let d = eye.distance(f.a + ab * t);
        let near = d < range + if f.is_near { FOREST_SLACK } else { 0.0 };
        if near == f.is_near {
            continue;
        }
        f.is_near = near;
        if near {
            let (s0, s1) = (f.s0, f.s1);
            let within = |s: f32| s >= s0 && s < s1;
            for o in course.obstacles.iter().filter(|o| within(o.s)) {
                let e = stand.spawn_obstacle(&mut commands, course, o, NearObstacle);
                f.near.push(e);
            }
            for m in course.markers.iter().filter(|m| within(m.s)) {
                let e = stand.spawn_flag(&mut commands, course, m, NearObstacle);
                f.near.push(e);
            }
            *vis = Visibility::Hidden;
        } else {
            for e in f.near.drain(..) {
                commands.entity(e).despawn();
            }
            *vis = Visibility::Inherited;
        }
    }
}

fn sky_mesh(look: &Look) -> Mesh {
    let mut b = MeshBuilder::default();
    let (top, hor, below) = (
        rgb(look.sky_top[0], look.sky_top[1], look.sky_top[2]),
        rgb(
            look.sky_horizon[0],
            look.sky_horizon[1],
            look.sky_horizon[2],
        ),
        rgb(look.sky_below[0], look.sky_below[1], look.sky_below[2]),
    );
    let sun = rgb(look.sun_color[0], look.sun_color[1], look.sun_color[2]);
    let (rings, segs) = (40u32, 64u32);
    const R: f32 = 5000.0;
    for i in 0..=rings {
        let el = -0.35 + (std::f32::consts::FRAC_PI_2 + 0.35) * i as f32 / rings as f32;
        for j in 0..=segs {
            let az = std::f32::consts::TAU * j as f32 / segs as f32;
            let d = Vec3::new(el.cos() * az.cos(), el.sin(), el.cos() * az.sin());
            let mut c = if d.y >= 0.0 {
                mix(hor, top, d.y.powf(0.55))
            } else {
                mix(hor, below, (-d.y * 6.0).min(1.0))
            };
            let k = d.dot(look.sun_dir).max(0.0);
            let glow = k.powf(400.0) * 2.5 + k.powf(24.0) * 0.35 + k.powf(4.0) * 0.08;
            for ch in 0..3 {
                c[ch] += sun[ch] * glow;
            }
            b.vertex(d * R, -d, c);
        }
    }
    for i in 0..rings {
        for j in 0..segs {
            let a = i * (segs + 1) + j;
            let bb = a + segs + 1;
            b.idx.extend([a, bb, a + 1, a + 1, bb, bb + 1]);
        }
    }
    b.build()
}

/// The valley's floor far below, and a ring of peaks.
fn spawn_scenery(
    commands: &mut Commands,
    course: &Course,
    look: &Look,
    meshes: &mut Assets<Mesh>,
    mat: Handle<StandardMaterial>,
    bake: Option<&Bake>,
) {
    let top = course.world(0.0, 0.0);
    let bottom = course.world(course.length, 0.0);
    let mid = (top + bottom) * 0.5;
    let snow = rgb(look.snow[0], look.snow[1], look.snow[2]);
    let rock = rgb(0.3, 0.29, 0.32);
    let mut b = MeshBuilder::default();
    // The floor.
    let y = bottom.y - 25.0;
    let e = 6000.0;
    b.quad(
        Vec3::new(mid.x - e, y, mid.z + e),
        Vec3::new(mid.x + e, y, mid.z + e),
        Vec3::new(mid.x + e, y, mid.z - e),
        Vec3::new(mid.x - e, y, mid.z - e),
        mix(snow, rgb(0.8, 0.86, 0.96), 0.3),
    );
    // The peaks, each pushed out until its foot is clear of the whole
    // valley the course runs down (a cone's foot is wide: one placed by
    // distance from the middle alone stood across Crystal Ridge's finish).
    let span = (top - bottom).length().max(600.0);
    let path: Vec<Vec3> = (0..=(course.length / 25.0) as usize)
        .map(|k| course.frame(k as f32 * 25.0).center)
        .collect();
    let clearance = sb_sim::course::FAR + course.half_width(course.finish_s) + 120.0;
    for i in 0..26u32 {
        let a = std::f32::consts::TAU * (i as f32 + unit(hash(i * 3 + course.seed)) * 0.6) / 26.0;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let mut dist = span * 0.6 + 500.0 + unit(hash(i * 7 + 1)) * 900.0;
        let h = top.y - y + 250.0 + unit(hash(i * 11 + 5)) * 700.0;
        let r = h * (0.8 + unit(hash(i * 13)) * 0.5);
        for _ in 0..40 {
            let base = Vec3::new(mid.x, y, mid.z) + out * dist;
            let near = path
                .iter()
                .map(|p| Vec2::new(p.x - base.x, p.z - base.z).length())
                .fold(f32::MAX, f32::min);
            let need = r + clearance;
            if near >= need {
                break;
            }
            dist += need - near + 10.0;
        }
        let base = Vec3::new(mid.x, y, mid.z) + out * dist;
        b.cone(base, r, 0.0, h, 9, rock, snow, 0.45, i);
    }
    if let Some(bake) = bake {
        b.shade(|c, n| bake.shade(c, n));
    }
    commands.spawn((
        CourseEntity,
        Mesh3d(meshes.add(b.build())),
        MeshMaterial3d(mat),
        NotShadowCaster,
    ));
}

fn tree_mesh(variant: u32) -> Mesh {
    let mut b = MeshBuilder::default();
    let trunk = rgb(0.32, 0.2, 0.12);
    b.cone(Vec3::ZERO, 0.32, 0.18, 2.2, 6, trunk, trunk, 0.0, 0);
    let green = [
        rgb(0.06, 0.2, 0.12),
        rgb(0.08, 0.24, 0.13),
        rgb(0.05, 0.17, 0.14),
    ][variant as usize % 3];
    let snow = rgb(0.92, 0.95, 1.0);
    let layers = 3 + variant % 2;
    let mut y = 1.3;
    let mut r = 2.3 - 0.2 * variant as f32;
    for l in 0..layers {
        let h = 3.3 - 0.35 * l as f32;
        b.cone(
            Vec3::Y * y,
            r,
            0.0,
            h,
            9,
            green,
            mix(green, snow, 0.9),
            0.25,
            variant * 31 + l,
        );
        y += h * 0.55;
        r *= 0.74;
    }
    b.build()
}

/// A tree from far off, in a tree's own frame: the lowest skirt of
/// branches, one cone for all above it, and a stick to the ground. Five
/// sides and no undersides, 13 triangles for a tree's 80 to 100.
fn far_tree(variant: u32) -> MeshBuilder {
    let mut b = MeshBuilder::default();
    let trunk = rgb(0.32, 0.2, 0.12);
    let green = [
        rgb(0.06, 0.2, 0.12),
        rgb(0.08, 0.24, 0.13),
        rgb(0.05, 0.17, 0.14),
    ][variant as usize % 3];
    let top = mix(green, rgb(0.92, 0.95, 1.0), 0.9);
    // The same heights and widths as `tree_mesh`'s layers.
    let layers = 3 + variant % 2;
    let r0 = 2.3 - 0.2 * variant as f32;
    let h0 = 3.3;
    let mut y = 1.3 + h0 * 0.55;
    let (y1, r1) = (y, r0 * 0.74);
    let mut tip = 1.3 + h0;
    for l in 1..layers {
        let h = 3.3 - 0.35 * l as f32;
        tip = y + h;
        y += h * 0.55;
    }
    let ring = |i: u32, n: u32, r: f32, y: f32, turn: f32| {
        let a = std::f32::consts::TAU * (i as f32 + turn) / n as f32;
        Vec3::new(a.cos() * r, y, a.sin() * r)
    };
    for i in 0..3 {
        b.tri(
            ring(i, 3, 0.3, 0.0, 0.0),
            Vec3::Y * 2.0,
            ring(i + 1, 3, 0.3, 0.0, 0.0),
            trunk,
        );
    }
    for (base, r, apex, turn) in [(1.3, r0, 1.3 + h0, 0.0), (y1, r1, tip, 0.5)] {
        for i in 0..5 {
            b.tri_snowy(
                ring(i, 5, r, base, turn),
                Vec3::Y * apex,
                ring(i + 1, 5, r, base, turn),
                green,
                top,
                2.2,
            );
        }
    }
    b
}

fn rock_builder(variant: u32) -> MeshBuilder {
    let mut b = MeshBuilder::default();
    b.rock(
        Vec3::Y * 0.4,
        1.0,
        variant * 101 + 3,
        rgb(0.36, 0.34, 0.35),
        rgb(0.93, 0.95, 1.0),
    );
    b
}

fn flag_mesh(color: [f32; 4]) -> Mesh {
    let mut b = MeshBuilder::default();
    b.cuboid(
        Vec3::Y * 1.0,
        Vec3::new(0.035, 1.0, 0.035),
        rgb(0.95, 0.95, 0.95),
    );
    b.cuboid(
        Vec3::new(0.0, 1.68, 0.32),
        Vec3::new(0.01, 0.28, 0.32),
        color,
    );
    b.build()
}

/// A gate across the piste, `hw` either side of the centre, in the
/// gate's own frame (x across, -z downhill).
fn gate_mesh(hw: f32, finish: bool) -> Mesh {
    let mut b = MeshBuilder::default();
    let post = rgb(0.85, 0.85, 0.9);
    let h = 7.5;
    for side in [-1.0, 1.0] {
        b.cuboid(
            Vec3::new(side * (hw + 0.6), h * 0.5, 0.0),
            Vec3::new(0.35, h * 0.5, 0.35),
            post,
        );
    }
    let n = 24;
    let w = 2.0 * (hw + 0.6) / n as f32;
    for i in 0..n {
        let x = -(hw + 0.6) + w * (i as f32 + 0.5);
        for row in 0..2 {
            let c = if finish {
                if (i + row) % 2 == 0 {
                    rgb(0.05, 0.05, 0.05)
                } else {
                    rgb(0.97, 0.97, 0.97)
                }
            } else if i % 2 == 0 {
                rgb(0.9, 0.12, 0.1)
            } else {
                rgb(0.98, 0.95, 0.9)
            };
            b.cuboid(
                Vec3::new(x, h - 0.45 - row as f32 * 0.7, 0.0),
                Vec3::new(w * 0.5, 0.35, 0.12),
                c,
            );
        }
    }
    b.build()
}

/// Keeps the sky dome centred on the camera.
fn follow_sky(
    cam: Query<&GlobalTransform, With<Camera3d>>,
    mut sky: Query<&mut Transform, With<SkyDome>>,
) {
    let Ok(c) = cam.single() else { return };
    for mut t in &mut sky {
        t.translation = c.translation();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    fn positions(m: &Mesh) -> Vec<[f32; 3]> {
        match m.attribute(Mesh::ATTRIBUTE_POSITION) {
            Some(VertexAttributeValues::Float32x3(p)) => p.clone(),
            _ => panic!("a mesh without positions"),
        }
    }

    /// What is drawn is what is ridden, at every level of detail: a
    /// coarser chunk's vertices are a subset of the finest one's, which
    /// are the course's own heights; only the skirts hang below.
    #[test]
    fn far_snow_is_the_same_snow_at_fewer_points() {
        for id in CourseId::ALL {
            let course = Course::new(id);
            let look = look(id);
            let rows = course.mesh_rows();
            let cols = course.mesh_columns();
            let grid = SnowGrid::new(&course, &look, &rows[96..=144], &cols, None);
            let fine = positions(&grid.mesh(1, false));
            assert_eq!(fine.len(), 49 * cols.len());
            let key = |p: &[f32; 3]| p.map(f32::to_bits);
            let all: std::collections::HashSet<_> = fine.iter().map(key).collect();
            let heights: std::collections::HashMap<_, _> = fine
                .iter()
                .map(|p| ((p[0].to_bits(), p[2].to_bits()), p[1]))
                .collect();
            let mut tris = vec![grid.mesh(1, false).indices().unwrap().len() / 3];
            for step in [2, 4] {
                let m = grid.mesh(step, true);
                let p = positions(&m);
                let body = p.len()
                    - 2 * SnowGrid::pick(cols.len(), cols.len() / 2, step, |c| grid.keep[c]).len();
                for v in &p[..body] {
                    assert!(
                        all.contains(&key(v)),
                        "{id:?} step {step}: {v:?} is not the snow's"
                    );
                }
                for v in &p[body..] {
                    let above = heights.get(&(v[0].to_bits(), v[2].to_bits()));
                    assert!(
                        above.is_some_and(|y| (y - v[1] - SKIRT).abs() < 1e-3),
                        "{id:?} step {step}: a skirt at {v:?} hangs from {above:?}"
                    );
                }
                tris.push(m.indices().unwrap().len() / 3);
            }
            // About a quarter and a sixteenth of the triangles (the pipe
            // keeps its dyed lines' columns at every level).
            assert!(
                tris[1] * 3 < tris[0] && tris[2] * 8 < tris[0],
                "{id:?}: {tris:?}"
            );
            // The first and last rows and columns stay: chunks meet there.
            for step in [2, 4] {
                let p = positions(&grid.mesh(step, false));
                assert_eq!(key(&p[0]), key(&fine[0]));
                assert_eq!(key(p.last().unwrap()), key(fine.last().unwrap()));
            }
        }
    }

    /// Every tree, rock and flag stands in exactly one stretch of forest,
    /// and a far tree is as tall and as wide as the tree it stands for.
    #[test]
    fn every_tree_is_in_one_stretch_of_forest() {
        for id in CourseId::ALL {
            let course = Course::new(id);
            let stretches = stretches(&course.mesh_rows());
            let holding = |s: f32| stretches.iter().filter(|(a, b)| s >= *a && s < *b).count();
            for o in &course.obstacles {
                assert_eq!(holding(o.s), 1, "{id:?}: the obstacle at {}", o.s);
            }
            for m in &course.markers {
                assert_eq!(holding(m.s), 1, "{id:?}: the flag at {}", m.s);
            }
        }
        for v in 0..3 {
            let size = |p: &[[f32; 3]]| {
                let top = p.iter().map(|p| p[1]).fold(0.0, f32::max);
                let wide = p.iter().map(|p| p[0].hypot(p[2])).fold(0.0, f32::max);
                (top, wide)
            };
            let (top, wide) = size(&positions(&tree_mesh(v)));
            let far = far_tree(v);
            let (far_top, far_wide) = size(&far.pos);
            assert!(
                (top - far_top).abs() < 0.01,
                "variant {v}: {top} m against {far_top}"
            );
            // The tree's rim is ragged (a quarter of its radius).
            assert!(
                (wide - far_wide).abs() < 0.2 * wide,
                "variant {v}: {wide} m against {far_wide}"
            );
            assert!(far.idx.len() / 3 == 13);
        }
    }

    /// The light worked out once is light: the sky's on every face, the
    /// sun's more on the faces turned to it, and flat snow in the open
    /// neither black nor blown out (the pipe's sun is low: 0.4).
    #[test]
    fn baked_light_is_the_suns_and_the_skys() {
        for id in CourseId::ALL {
            let look = look(id);
            let bake = Bake::new(&look);
            let away = bake.light(-look.sun_dir);
            let toward = bake.light(look.sun_dir);
            let flat = bake.light(Vec3::Y);
            assert!(away.min_element() > 0.05, "{id:?}: no sky light, {away}");
            assert!(toward.max_element() > away.max_element());
            assert!(
                (0.3..2.0).contains(&flat.max_element()),
                "{id:?}: flat snow lit {flat}"
            );
        }
    }
}
