//! The desktop camera, three ways (C, or Y on a pad, cycles them):
//!
//! - **chase**: behind Rover, swinging round after its heading;
//! - **orbit**: fixed in the world's directions, following Rover;
//! - **ride**: on Rover's mast, looking ahead (the view a VR ride-along
//!   will have).
//!
//! Dragging with a mouse button or the right stick turns the view about
//! Rover in chase and orbit; the wheel zooms. A click of the right stick
//! (or V) puts the view back behind Rover.

use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::light::cluster::{ClusterConfig, GlobalClusterSettings};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use bevy::render::view::Msaa;
use pk_shell::gamepad::{PadFrame, button};

use crate::Launch;
use crate::drive::{Driver, Stepped};

#[derive(Component)]
pub struct MainCamera;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraMode {
    #[default]
    Chase,
    Orbit,
    Ride,
}

impl CameraMode {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "chase" => Some(Self::Chase),
            "orbit" => Some(Self::Orbit),
            "ride" => Some(Self::Ride),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Chase => "chase",
            Self::Orbit => "orbit",
            Self::Ride => "ride",
        }
    }

    fn next(self) -> Self {
        match self {
            Self::Chase => Self::Orbit,
            Self::Orbit => Self::Ride,
            Self::Ride => Self::Chase,
        }
    }
}

#[derive(Resource, Debug)]
pub struct View {
    pub mode: CameraMode,
    /// The turn about Rover from straight behind (chase) or from the
    /// world's +Z (orbit), rad; the angle above the horizon; the distance.
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    /// The heading the chase camera has swung round to.
    heading: f32,
    focus: Vec3,
    /// How far back the walls let it be now.
    room: f32,
}

impl Default for View {
    fn default() -> Self {
        Self {
            mode: CameraMode::Chase,
            yaw: 0.0,
            pitch: 0.32,
            distance: 3.4,
            heading: 0.0,
            focus: Vec3::ZERO,
            room: 3.4,
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<View>()
        .add_systems(Startup, (spawn, no_light_clustering))
        .add_systems(Update, follow.after(Stepped));
}

/// No light clustering (as the other games): the sun is the only light.
fn no_light_clustering(settings: Option<ResMut<GlobalClusterSettings>>) {
    if let Some(mut s) = settings {
        s.gpu_clustering = None;
    }
}

fn spawn(mut commands: Commands, launch: Res<Launch>, mut view: ResMut<View>, d: Res<Driver>) {
    if let Some(m) = launch.camera {
        view.mode = m;
    }
    view.heading = d.obs.yaw();
    view.focus = Vec3::from(d.obs.position);
    commands.spawn((
        MainCamera,
        Camera3d::default(),
        ClusterConfig::None,
        Msaa::Sample4,
        Tonemapping::AcesFitted,
        DistanceFog {
            color: crate::scene::SKY,
            directional_light_color: Color::srgba(1.0, 0.94, 0.82, 0.25),
            directional_light_exponent: 18.0,
            falloff: FogFalloff::Linear {
                start: 25.0,
                end: 110.0,
            },
        },
        Projection::Perspective(PerspectiveProjection {
            fov: 60f32.to_radians(),
            near: 0.03,
            far: 400.0,
            ..default()
        }),
        Transform::from_xyz(0.0, 1.5, 10.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

/// The shortest signed turn from `a` to `b`.
fn wrap(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

#[allow(clippy::too_many_arguments)] // A Bevy system: each argument is a resource it reads.
fn follow(
    time: Res<Time>,
    d: Res<Driver>,
    launch: Res<Launch>,
    keys: Res<ButtonInput<KeyCode>>,
    pad: Res<PadFrame>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    mut view: ResMut<View>,
    mut cam: Query<&mut Transform, With<MainCamera>>,
) {
    let dt = time.delta_secs().min(0.1);
    if keys.just_pressed(KeyCode::KeyC) || pad.just_pressed(button::NORTH) {
        view.mode = view.mode.next();
        view.yaw = 0.0;
    }
    if keys.just_pressed(KeyCode::KeyV) || pad.just_pressed(button::R3) {
        view.yaw = 0.0;
        view.pitch = View::default().pitch;
    }
    if buttons.pressed(MouseButton::Left) || buttons.pressed(MouseButton::Right) {
        view.yaw -= motion.delta.x * 0.005;
        view.pitch = (view.pitch + motion.delta.y * 0.004).clamp(-0.1, 1.4);
    }
    view.yaw -= pad.right.x * 2.2 * dt;
    view.yaw += launch.pan.unwrap_or(0.0) * dt;
    view.pitch = (view.pitch - pad.right.y * 1.5 * dt).clamp(-0.1, 1.4);
    let lines = match scroll.unit {
        MouseScrollUnit::Line => scroll.delta.y,
        MouseScrollUnit::Pixel => scroll.delta.y / 40.0,
    };
    view.distance = (view.distance * (-lines * 0.1).exp()).clamp(1.2, 30.0);

    // Where Rover is drawn this frame (between its last two steps).
    let (a, b, t) = d.between();
    let (a, b) = (&a.chassis, &b.chassis);
    let pos = Vec3::from(a.position).lerp(Vec3::from(b.position), t);
    let rot = Quat::from_array(a.rotation).slerp(Quat::from_array(b.rotation), t);

    let Ok(mut tf) = cam.single_mut() else {
        return;
    };
    if let Some([x, y, z, yaw, pitch]) = launch.eye {
        *tf = Transform::from_xyz(x, y, z).with_rotation(
            Quat::from_rotation_y(-yaw.to_radians()) * Quat::from_rotation_x(pitch.to_radians()),
        );
        return;
    }
    if view.mode == CameraMode::Ride {
        // On the mast, a little above the sensor head.
        let hy = d.sim.config().chassis.half_extents[1];
        let hz = d.sim.config().chassis.half_extents[2];
        let eye = pos + rot * Vec3::new(0.0, hy + 0.40, -hz * 0.55 + 0.02);
        *tf = Transform::from_translation(eye).with_rotation(rot * Quat::from_rotation_x(-0.12));
        return;
    }
    // The heading, from the rover's forward projected flat. Not while it is
    // standing on its tail or lying on its roof: a backflip (up a wall, say)
    // turns its forward round, which would swing the camera to the far side
    // of whatever it flipped off.
    let fwd = rot * Vec3::NEG_Z;
    let upright = (rot * Vec3::Y).y > 0.3;
    let heading = if upright && fwd.x.abs() + fwd.z.abs() > 1e-3 {
        fwd.x.atan2(-fwd.z)
    } else {
        view.heading
    };
    let k = 1.0 - (-dt * 2.5).exp();
    view.heading = wrap(view.heading + wrap(heading - view.heading) * k);
    let kf = 1.0 - (-dt * 12.0).exp();
    view.focus = view.focus.lerp(pos + Vec3::Y * 0.15, kf);
    let around = match view.mode {
        CameraMode::Chase => view.heading + view.yaw,
        _ => view.yaw,
    };
    // Behind: opposite the heading (forward is (sin h, -cos h) in x, z).
    let dir = Vec3::new(
        -around.sin() * view.pitch.cos(),
        view.pitch.sin(),
        around.cos() * view.pitch.cos(),
    );
    // Not through a wall: as far back as there is room for, in quickly and
    // out again gently. Not in at once: a trunk or a post crossing the
    // line behind Rover as the view turns would throw the eye a third of a
    // metre in one frame (R8); in over a few frames it is a quick push in,
    // and the eye is inside the thing no longer than that.
    let room = d
        .sim
        .clear(view.focus.to_array(), dir.to_array(), view.distance + 0.2);
    let room = (room - 0.2).clamp(0.5, view.distance);
    let k = 1.0 - (-dt * if room < view.room { 14.0 } else { 3.0 }).exp();
    view.room += (room - view.room) * k;
    let mut eye = view.focus + dir * view.room;
    eye.y = eye.y.max(d.sim.level().floor(eye.x, eye.z) + 0.15);
    *tf = Transform::from_translation(eye).looking_at(view.focus, Vec3::Y);
}
