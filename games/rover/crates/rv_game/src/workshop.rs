//! The workshop drawn: the level's one mesh with its baked light, the door's
//! curtain, and the material they and Rover share. The sun and its shadows
//! are Bevy's; the lamps, the bounce and how much sky gets in are baked
//! (`rv_sim::workshop::light`).

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use rv_sim::Level;
use rv_sim::workshop::{self, light::Light, light::probe, mesh::LevelMesh};

use crate::drive::Driver;
use crate::scene::LevelPiece;

pub type Lit = ExtendedMaterial<StandardMaterial, Baked>;

/// How strong a baked light of 1 is here, beside Bevy's sun.
const STRENGTH: f32 = 1.5;

#[derive(Clone, Copy, Debug, ShaderType)]
pub struct BakedUniform {
    pub probe: Vec4,
    pub how: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub struct Baked {
    #[uniform(100)]
    pub light: BakedUniform,
}

impl MaterialExtension for Baked {
    fn fragment_shader() -> ShaderRef {
        "embedded://rv_game/lit.wgsl".into()
    }

    fn enable_prepass() -> bool {
        false
    }
}

impl Baked {
    /// The level's own: its corners carry their light.
    fn still() -> Self {
        Self {
            light: BakedUniform {
                probe: Vec4::ZERO,
                how: Vec4::new(0.0, 1.0e4, STRENGTH, 0.0),
            },
        }
    }

    /// Something that moves, out in the open.
    pub fn moving() -> Self {
        Self {
            light: BakedUniform {
                probe: Vec4::new(0.0, 0.0, 0.0, 1.0),
                how: Vec4::new(1.0, 1.0e4, STRENGTH, 0.0),
            },
        }
    }

    fn set(&mut self, l: Light, open: f32) {
        let [r, g, b] = l.lamps;
        self.light.probe = Vec4::new(r, g, b, l.sky_at(open));
    }
}

/// The level's mesh, whose sky light changes as the door opens.
#[derive(Component)]
struct Shell {
    door: f32,
}

#[derive(Component)]
struct Curtain;

/// Rover's materials, which take the light of wherever it is.
#[derive(Resource, Default)]
pub struct RoverPaint(pub Vec<Handle<Lit>>);

pub fn plugin(app: &mut App) {
    bevy::asset::embedded_asset!(app, "lit.wgsl");
    app.add_plugins(MaterialPlugin::<Lit>::default())
        .init_resource::<RoverPaint>()
        .add_systems(Update, (door, light_rover).after(crate::drive::Stepped));
}

/// Each corner's sky, with the door `open` 0 to 1.
fn skies(m: &LevelMesh, open: f32) -> Vec<[f32; 2]> {
    m.verts
        .iter()
        .map(|v| {
            let l = Light::decode(v.light);
            [l.lamps[2], l.sky_at(open)]
        })
        .collect()
}

fn mesh_of(m: &LevelMesh, open: f32) -> Mesh {
    let linear = |c: u8| (c as f32 / 255.0).powf(2.2);
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all())
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_POSITION,
            m.verts.iter().map(|v| v.pos).collect::<Vec<_>>(),
        )
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_NORMAL,
            m.verts.iter().map(|v| v.normal).collect::<Vec<_>>(),
        )
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_COLOR,
            m.verts
                .iter()
                .map(|v| {
                    let [r, g, b] = v.color.map(linear);
                    [r, g, b, v.look as f32 / 255.0]
                })
                .collect::<Vec<_>>(),
        )
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_UV_0,
            m.verts
                .iter()
                .map(|v| {
                    let l = Light::decode(v.light).lamps;
                    [l[0], l[1]]
                })
                .collect::<Vec<_>>(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, skies(m, open))
        .with_inserted_indices(Indices::U32(m.indices.clone()))
}

/// The baked level, kept for the door's changes to its light.
#[derive(Resource)]
struct Source(LevelMesh);

pub fn spawn(
    commands: &mut Commands,
    door: f32,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<Lit>,
) {
    let still = materials.add(Lit {
        base: StandardMaterial::default(),
        extension: Baked::still(),
    });
    let level = workshop::mesh::level();
    commands.spawn((
        LevelPiece,
        Shell { door },
        Mesh3d(meshes.add(mesh_of(&level, door))),
        MeshMaterial3d(still.clone()),
    ));
    commands.insert_resource(Source(level));
    // The trees and ferns, whose light the door doesn't change; and the
    // hillside past the map. In this fog the sun is too weak for the trees'
    // shadows to be worth drawing: their shade is in the ground's baked sky.
    commands.spawn((
        LevelPiece,
        Mesh3d(meshes.add(mesh_of(&workshop::mesh::flora(), 1.0))),
        MeshMaterial3d(still.clone()),
        NotShadowCaster,
    ));
    commands.spawn((
        LevelPiece,
        Mesh3d(meshes.add(mesh_of(&workshop::mesh::land(), 1.0))),
        MeshMaterial3d(still),
        NotShadowCaster,
    ));
    let mut skin = Baked::moving();
    skin.light.how.y = workshop::DOOR_HEIGHT + 0.02;
    commands.spawn((
        LevelPiece,
        Curtain,
        Mesh3d(meshes.add(mesh_of(&workshop::mesh::curtain(), 0.0))),
        MeshMaterial3d(materials.add(Lit {
            base: StandardMaterial::default(),
            extension: skin,
        })),
        NotShadowCaster,
    ));
}

/// The curtain where the simulation has it, and the daylight it lets in.
fn door(
    d: Res<Driver>,
    source: Option<Res<Source>>,
    camera: Query<&Transform, (With<crate::camera::MainCamera>, Without<Curtain>)>,
    mut curtain: Query<(&mut Transform, &MeshMaterial3d<Lit>), With<Curtain>>,
    mut shell: Query<(&mut Shell, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Lit>>,
) {
    let open = d.sim.door();
    for (mut tf, material) in &mut curtain {
        let at = workshop::door_pose(open * workshop::DOOR_HEIGHT).translation;
        tf.translation = Vec3::new(at.x, at.y, at.z);
        // Lit from inside or out by which side it is seen from.
        let inside = camera
            .single()
            .is_ok_and(|c| c.translation.z > workshop::DOOR_Z);
        if let Some(mut m) = materials.get_mut(&material.0) {
            let z = if inside { 0.7 } else { -0.9 };
            m.extension.set(probe(workshop::DOOR_X, z), open);
        }
    }
    let Some(source) = source else { return };
    for (mut shell, mesh) in &mut shell {
        // In a few steps, not every frame: it is the whole mesh again.
        let step = (open * 8.0).round() / 8.0;
        if step != shell.door {
            shell.door = step;
            if let Some(mut m) = meshes.get_mut(&mesh.0) {
                m.insert_attribute(Mesh::ATTRIBUTE_UV_1, skies(&source.0, step));
            }
        }
    }
}

fn light_rover(d: Res<Driver>, paint: Res<RoverPaint>, mut materials: ResMut<Assets<Lit>>) {
    let [x, _, z] = d.pose.chassis.position;
    let l = match d.sim.level() {
        Level::Pad => Light::DAY,
        Level::Workshop => probe(x, z),
    };
    for h in &paint.0 {
        if let Some(mut m) = materials.get_mut(h) {
            m.extension.set(l, d.sim.door());
        }
    }
}
