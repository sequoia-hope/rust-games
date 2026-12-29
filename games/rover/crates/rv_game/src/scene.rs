//! What is drawn: the sun and sky, the level (the workshop, or the test pad
//! from the simulation's own colliders), and Rover's parts placed from the simulation
//! each frame, between its last two steps.

use bevy::asset::RenderAssetUsages;
use bevy::image::{Image, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::{CascadeShadowConfigBuilder, GlobalAmbientLight, NotShadowCaster};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use rv_sim::{BodyPose, Level, Surface};

use crate::drive::Driver;
use crate::workshop::{self, Baked, Lit, RoverPaint};

pub const SKY: Color = Color::srgb(0.62, 0.74, 0.86);
/// The forest's fog, and the sky seen through it.
pub const FOG: Color = Color::srgb(0.69, 0.73, 0.72);

/// Anything that belongs to the level, and goes with it.
#[derive(Component)]
pub struct LevelPiece;

/// The sun.
#[derive(Component)]
struct Sun;

/// The second, unshadowed sun: the test pad's only (the workshop's sky is
/// baked, and a light with no shadow would come through its roof).
#[derive(Component)]
struct Fill;

/// One of Rover's parts, placed from the simulation.
#[derive(Component, Clone, Copy, Debug)]
pub enum Part {
    Chassis,
    Knuckle(usize),
    Wheel(usize),
    /// A shock absorber: drawn from its mount on the chassis to the knuckle.
    Shock(usize),
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, (lights, rover))
        .add_systems(Update, (place_parts, level).after(crate::drive::Stepped));
}

fn lights(mut commands: Commands) {
    commands.spawn((
        Sun,
        DirectionalLight {
            color: Color::srgb(1.0, 0.95, 0.86),
            illuminance: 16_000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: if cfg!(pk_webgl2) { 1 } else { 3 },
            minimum_distance: 0.3,
            maximum_distance: 60.0,
            first_cascade_far_bound: 8.0,
            overlap_proportion: 0.25,
        }
        .build(),
        Transform::from_translation(Vec3::from(rv_sim::workshop::light::SUN))
            .looking_at(Vec3::ZERO, Vec3::Y),
    ));
    if !cfg!(pk_webgl2) {
        // A cool fill from the sky opposite the sun.
        commands.spawn((
            Fill,
            DirectionalLight {
                color: Color::srgb(0.66, 0.76, 0.95),
                illuminance: 2_500.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(30.0, 30.0, -25.0).looking_at(Vec3::ZERO, Vec3::Y),
        ));
    }
}

/// A tileable texture: noise, with darker lines every `grid` pixels (0: none).
fn texture(n: usize, base: [f32; 3], grain: f32, grid: usize, seed: u32) -> Image {
    let mut px = vec![0u8; n * n * 4];
    let mut s = seed.wrapping_mul(2_654_435_761).max(1);
    let mut rnd = || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        (s as f32 / u32::MAX as f32) * 2.0 - 1.0
    };
    for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (i % n, i / n);
        let line = grid > 0 && (x % grid == 0 || y % grid == 0);
        let g = rnd() * grain + if line { -26.0 } else { 0.0 };
        for c in 0..3 {
            p[c] = (base[c] + g).clamp(0.0, 255.0) as u8;
        }
        p[3] = 255;
    }
    let mut img = Image::new(
        Extent3d {
            width: n as u32,
            height: n as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        px,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    img
}

/// A mesh with flat shading from triangles in world space; its UVs are
/// the world's metres on the plane the triangle faces most, so textures
/// keep their scale on every face.
fn flat_mesh(positions: &[[f32; 3]], indices: &[u32], uv_scale: f32) -> Mesh {
    let mut pos = Vec::with_capacity(indices.len());
    let mut nor = Vec::with_capacity(indices.len());
    let mut uv = Vec::with_capacity(indices.len());
    for tri in indices.as_chunks::<3>().0 {
        let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(positions[tri[k] as usize]));
        let n = (b - a).cross(c - a).normalize_or_zero();
        let m = n.abs();
        for p in [a, b, c] {
            pos.push(p.to_array());
            nor.push(n.to_array());
            let (u, v) = if m.y >= m.x && m.y >= m.z {
                (p.x, p.z)
            } else if m.x >= m.z {
                (p.z, p.y)
            } else {
                (p.x, p.y)
            };
            uv.push([u * uv_scale, v * uv_scale]);
        }
    }
    let n = pos.len() as u32;
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_indices(Indices::U32((0..n).collect()));
    mesh
}

/// Draws the level the simulation is in, whenever that changes.
#[allow(clippy::too_many_arguments)] // A Bevy system.
fn level(
    mut commands: Commands,
    driver: Res<Driver>,
    mut drawn: Local<Option<Level>>,
    old: Query<Entity, With<LevelPiece>>,
    mut fill: Query<&mut Visibility, With<Fill>>,
    mut sun: Query<&mut DirectionalLight, With<Sun>>,
    mut fog: Query<&mut bevy::pbr::DistanceFog>,
    mut clear: ResMut<ClearColor>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut lit: ResMut<Assets<Lit>>,
    mut images: ResMut<Assets<Image>>,
) {
    let now = driver.sim.level();
    if *drawn == Some(now) {
        return;
    }
    *drawn = Some(now);
    for e in &old {
        commands.entity(e).despawn();
    }
    let workshop = now == Level::Workshop;
    for mut v in &mut fill {
        *v = if workshop {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
    for mut s in &mut sun {
        // In the forest's fog the sun is a pale warmth, most of the light
        // the grey sky's.
        s.illuminance = if workshop { 2_000.0 } else { 16_000.0 };
    }
    let bright = if cfg!(pk_webgl2) { 1.5 } else { 1.0 };
    (ambient.color, ambient.brightness) = if workshop {
        (Color::srgb(0.84, 0.9, 0.9), 2_000.0 * bright)
    } else {
        (Color::srgb(0.78, 0.84, 0.95), 600.0 * bright)
    };
    clear.0 = if workshop { FOG } else { SKY };
    for mut f in &mut fog {
        (f.color, f.falloff) = if workshop {
            // Thin close by, then closing in.
            let density = rv_sim::workshop::FOG;
            (FOG, bevy::pbr::FogFalloff::ExponentialSquared { density })
        } else {
            (
                SKY,
                bevy::pbr::FogFalloff::Linear {
                    start: 25.0,
                    end: 110.0,
                },
            )
        };
    }
    if workshop {
        workshop::spawn(&mut commands, driver.sim.door(), &mut meshes, &mut lit);
    } else {
        pad(
            &mut commands,
            &driver,
            &mut meshes,
            &mut materials,
            &mut images,
        );
    }
}

fn pad(
    commands: &mut Commands,
    driver: &Driver,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
) {
    // Concrete with a line every metre: what the eye reads speed from.
    let concrete = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(texture(256, [168.0, 166.0, 160.0], 9.0, 128, 1))),
        perceptual_roughness: 0.92,
        ..default()
    });
    let dirt = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(texture(128, [128.0, 98.0, 70.0], 22.0, 0, 2))),
        perceptual_roughness: 0.97,
        ..default()
    });
    let wood = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(texture(128, [176.0, 134.0, 88.0], 12.0, 32, 3))),
        perceptual_roughness: 0.8,
        ..default()
    });
    let rock = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(texture(128, [122.0, 116.0, 108.0], 26.0, 0, 4))),
        perceptual_roughness: 0.9,
        ..default()
    });
    for m in driver.sim.static_meshes() {
        let (material, uv_scale) = match m.surface {
            // The concrete's texture spans 2 m, its lines 1 m apart.
            Surface::Concrete => (concrete.clone(), 0.5),
            Surface::Dirt => (dirt.clone(), 0.5),
            Surface::Wood => (wood.clone(), 1.0),
            Surface::Rock => (rock.clone(), 0.7),
            // Nothing on the pad is these.
            Surface::Gravel | Surface::Metal => (dirt.clone(), 0.5),
        };
        let mut e = commands.spawn((
            LevelPiece,
            Mesh3d(meshes.add(flat_mesh(&m.positions, &m.indices, uv_scale))),
            MeshMaterial3d(material),
        ));
        if m.surface == Surface::Concrete && m.positions.len() == 8 && m.positions[0][1] < 0.0 {
            // The ground slab casts nothing worth a shadow.
            e.insert(NotShadowCaster);
        }
    }
}

fn rover(
    mut commands: Commands,
    driver: Res<Driver>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Lit>>,
    mut paints: ResMut<RoverPaint>,
) {
    let mut paint_of = |base: StandardMaterial| {
        let h = materials.add(Lit {
            base,
            extension: Baked::moving(),
        });
        paints.0.push(h.clone());
        h
    };
    let cfg = driver.sim.config();
    let [hx, hy, hz] = cfg.chassis.half_extents;
    let paint = paint_of(StandardMaterial {
        base_color: Color::srgb(0.93, 0.55, 0.12),
        perceptual_roughness: 0.55,
        ..default()
    });
    let dark = paint_of(StandardMaterial {
        base_color: Color::srgb(0.13, 0.14, 0.15),
        perceptual_roughness: 0.7,
        ..default()
    });
    let metal = paint_of(StandardMaterial {
        base_color: Color::srgb(0.62, 0.64, 0.66),
        metallic: 0.8,
        perceptual_roughness: 0.35,
        ..default()
    });
    let rubber = paint_of(StandardMaterial {
        base_color: Color::srgb(0.07, 0.07, 0.075),
        perceptual_roughness: 0.95,
        ..default()
    });
    let lamp = paint_of(StandardMaterial {
        base_color: Color::srgb(1.0, 0.96, 0.85),
        emissive: LinearRgba::rgb(6.0, 5.6, 4.6),
        ..default()
    });
    let cuboid = |meshes: &mut Assets<Mesh>, x: f32, y: f32, z: f32| {
        meshes.add(Cuboid::new(2.0 * x, 2.0 * y, 2.0 * z))
    };

    // The chassis: a box with a dark deck, a sensor head on a mast at the
    // front and lamps on its nose (so its front reads at a glance).
    commands
        .spawn((Part::Chassis, Transform::default(), Visibility::default()))
        .with_children(|c| {
            c.spawn((
                Mesh3d(cuboid(&mut meshes, hx, hy, hz)),
                MeshMaterial3d(paint.clone()),
            ));
            c.spawn((
                Mesh3d(cuboid(&mut meshes, hx * 0.86, 0.012, hz * 0.8)),
                MeshMaterial3d(dark.clone()),
                Transform::from_xyz(0.0, hy + 0.012, 0.04),
            ));
            // Mast and head.
            c.spawn((
                Mesh3d(meshes.add(Cylinder::new(0.022, 0.28))),
                MeshMaterial3d(metal.clone()),
                Transform::from_xyz(0.0, hy + 0.14, -hz * 0.55),
            ));
            c.spawn((
                Mesh3d(cuboid(&mut meshes, 0.11, 0.045, 0.05)),
                MeshMaterial3d(dark.clone()),
                Transform::from_xyz(0.0, hy + 0.30, -hz * 0.55),
            ));
            for x in [-0.05, 0.05] {
                c.spawn((
                    Mesh3d(meshes.add(Sphere::new(0.018))),
                    MeshMaterial3d(lamp.clone()),
                    Transform::from_xyz(x, hy + 0.30, -hz * 0.55 - 0.05),
                ));
            }
            // Lamps on the nose, and a bumper bar.
            for x in [-hx * 0.7, hx * 0.7] {
                c.spawn((
                    Mesh3d(cuboid(&mut meshes, 0.04, 0.022, 0.006)),
                    MeshMaterial3d(lamp.clone()),
                    Transform::from_xyz(x, hy * 0.35, -hz - 0.006),
                ));
            }
            for z in [-hz - 0.03, hz + 0.03] {
                c.spawn((
                    Mesh3d(cuboid(&mut meshes, hx * 0.9, 0.02, 0.02)),
                    MeshMaterial3d(dark.clone()),
                    Transform::from_xyz(0.0, -hy * 0.5, z),
                ));
            }
        });

    let w = &cfg.wheels;
    let tire = meshes.add(Cylinder::new(w.radius - 0.012, w.width));
    let hub = meshes.add(Cylinder::new(w.radius * 0.55, w.width + 0.01));
    let lug = cuboid(&mut meshes, 0.45 * w.width, 0.012, 0.022);
    let knuckle = cuboid(&mut meshes, 0.03, 0.06, 0.04);
    let shock = meshes.add(Cylinder::new(0.018, 1.0));
    // The cylinder's axis is Y; the axle is X.
    let axle = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    for i in 0..4 {
        commands
            .spawn((Part::Wheel(i), Transform::default(), Visibility::default()))
            .with_children(|c| {
                c.spawn((
                    Mesh3d(tire.clone()),
                    MeshMaterial3d(rubber.clone()),
                    Transform::from_rotation(axle),
                ));
                c.spawn((
                    Mesh3d(hub.clone()),
                    MeshMaterial3d(metal.clone()),
                    Transform::from_rotation(axle),
                ));
                // Tread lugs, so the spin shows.
                let n = 14;
                for k in 0..n {
                    let a = k as f32 / n as f32 * std::f32::consts::TAU;
                    let r = w.radius - 0.008;
                    c.spawn((
                        Mesh3d(lug.clone()),
                        MeshMaterial3d(rubber.clone()),
                        Transform::from_xyz(0.0, r * a.cos(), r * a.sin())
                            .with_rotation(Quat::from_rotation_x(a)),
                    ));
                }
            });
        commands.spawn((
            Part::Knuckle(i),
            Mesh3d(knuckle.clone()),
            MeshMaterial3d(dark.clone()),
            Transform::default(),
        ));
        commands.spawn((
            Part::Shock(i),
            Mesh3d(shock.clone()),
            MeshMaterial3d(metal.clone()),
            Transform::default(),
        ));
    }
}

fn lerp_pose(a: &BodyPose, b: &BodyPose, t: f32) -> Transform {
    let pa = Vec3::from(a.position);
    let pb = Vec3::from(b.position);
    let ra = Quat::from_array(a.rotation);
    let rb = Quat::from_array(b.rotation);
    Transform::from_translation(pa.lerp(pb, t)).with_rotation(ra.slerp(rb, t))
}

fn place_parts(driver: Res<Driver>, mut parts: Query<(&Part, &mut Transform)>) {
    let (a, b, t) = (&driver.prev_pose, &driver.pose, driver.alpha);
    let cfg = driver.sim.config();
    let chassis = lerp_pose(&a.chassis, &b.chassis, t);
    let knuckles: [Transform; 4] =
        std::array::from_fn(|i| lerp_pose(&a.knuckles[i], &b.knuckles[i], t));
    for (part, mut tf) in &mut parts {
        *tf = match *part {
            Part::Chassis => chassis,
            Part::Knuckle(i) => knuckles[i],
            Part::Wheel(i) => lerp_pose(&a.wheels[i], &b.wheels[i], t),
            Part::Shock(i) => {
                // From the chassis, above the wheel's mount, to the knuckle,
                // set inboard of the tire.
                let side = if rv_sim::drive::is_left(i) { -1.0 } else { 1.0 };
                let x = side * (0.5 * cfg.wheels.track - 0.5 * cfg.wheels.width - 0.03);
                let z = if rv_sim::drive::is_front(i) {
                    -0.5
                } else {
                    0.5
                } * cfg.wheels.wheelbase;
                let top = chassis.transform_point(Vec3::new(x, cfg.chassis.half_extents[1], z));
                let bottom =
                    knuckles[i].translation + chassis.rotation * Vec3::new(-side * 0.09, 0.0, 0.0);
                let d = top - bottom;
                Transform::from_translation(0.5 * (top + bottom))
                    .with_rotation(Quat::from_rotation_arc(Vec3::Y, d.normalize_or(Vec3::Y)))
                    .with_scale(Vec3::new(1.0, d.length(), 1.0))
            }
        };
    }
}
