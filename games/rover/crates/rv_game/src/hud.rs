//! The readout: speed, steering mode, tilt, each corner's suspension and
//! grip, and the keys. H hides it.

use bevy::prelude::*;

use crate::camera::View;
use crate::drive::{Driver, Stepped};

#[derive(Component)]
struct Readout;

#[derive(Component)]
struct Help;

#[derive(Component)]
struct Notice;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, spawn)
        .add_systems(Update, update.after(Stepped));
}

const HELP: &str = "W/S or Up/Down drive | A/D or Left/Right steer | Shift crawl | Space stop\n\
M steering mode | C camera | drag to look | wheel zoom | V look ahead\n\
E the workshop's door | 1-7 workshop, yard, lounge, rock garden, road, grove, gate | 8-9 test pad | N next spot | R back to the spot | P pause | F5 read rover.toml again | H hide\n\
Pad: RT/LT or left stick drive | left stick steer | RB crawl | A door | X mode | Y camera | Back reset";

fn spawn(mut commands: Commands) {
    let font = TextFont {
        font_size: FontSize::Px(15.0),
        ..default()
    };
    let shadow = TextShadow {
        offset: Vec2::splat(1.5),
        color: Color::srgba(0.0, 0.0, 0.0, 0.85),
    };
    commands.spawn((
        Readout,
        Text::new(""),
        font.clone(),
        shadow,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(12.0),
            top: Val::Px(10.0),
            ..default()
        },
    ));
    commands.spawn((
        Help,
        Text::new(HELP),
        TextFont {
            font_size: FontSize::Px(13.0),
            ..default()
        },
        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.8)),
        shadow,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(12.0),
            bottom: Val::Px(10.0),
            ..default()
        },
    ));
    commands.spawn((
        Notice,
        Text::new(""),
        font,
        TextColor(Color::srgb(1.0, 0.86, 0.5)),
        shadow,
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(14.0),
            top: Val::Px(10.0),
            ..default()
        },
    ));
}

#[allow(clippy::type_complexity)]
fn update(
    d: Res<Driver>,
    view: Res<View>,
    keys: Res<ButtonInput<KeyCode>>,
    mut texts: ParamSet<(
        Query<&mut Text, With<Readout>>,
        Query<&mut Text, With<Notice>>,
        Query<&mut Visibility, With<Help>>,
        Query<&mut Visibility, With<Readout>>,
    )>,
    mut shown: Local<Option<bool>>,
) {
    let on = shown.get_or_insert(true);
    if keys.just_pressed(KeyCode::KeyH) {
        *on = !*on;
    }
    let vis = if *on {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for mut v in &mut texts.p2() {
        *v = vis;
    }
    for mut v in &mut texts.p3() {
        *v = vis;
    }

    let o = &d.obs;
    let cfg = d.sim.config();
    let corner = |w: usize| {
        let squash = o.suspension[w] / cfg.suspension.travel;
        format!(
            "{}{:>3.0}%{}",
            if o.wheel_contact[w] { "*" } else { " " },
            squash * 100.0,
            if (o.wheel_speed[w] - o.forward_speed()).abs() > 0.3 && o.wheel_contact[w] {
                " slip"
            } else {
                "     "
            }
        )
    };
    let pitch_roll = {
        let q = Quat::from_array(o.rotation);
        let (_, pitch, roll) = q.to_euler(EulerRot::YXZ);
        (pitch.to_degrees(), roll.to_degrees())
    };
    let line = format!(
        "{:>5.2} m/s  {:>4.1} km/h{}\n\
         steering {} | camera {} | {}\n\
         pitch {:>5.1} deg  roll {:>5.1} deg{}\n\
         {}   {}\n\
         {}   {}\n\
         throttle {:>+5.2}  steer {:>+5.2}",
        o.forward_speed(),
        o.forward_speed().abs() * 3.6,
        if d.paused { "   PAUSED" } else { "" },
        d.sim.mode().name(),
        view.mode.name(),
        rv_sim::SPOTS[d.spawn].name,
        pitch_roll.0,
        pitch_roll.1,
        if o.belly_contact { "   belly down" } else { "" },
        corner(0),
        corner(1),
        corner(2),
        corner(3),
        d.throttle,
        d.steer,
    );
    if let Ok(mut t) = texts.p0().single_mut() {
        t.0 = line;
    }
    if let Ok(mut t) = texts.p1().single_mut() {
        t.0 = d.notice.as_ref().map(|n| n.0.clone()).unwrap_or_default();
    }
}
