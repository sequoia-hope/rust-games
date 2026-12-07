//! Stylized low-poly 3D character, entity, and minigame FX meshes for Quest 1.
//!
//! All directional characters and vehicles face `-Z` with `+Y` up (matching
//! `vp_sim::facing(yaw)`). Arm meshes pivot at the shoulder `(0, 0, 0)` and
//! extend downward along `-Y` so positive X rotation raises them forward to
//! wave or gesture. Every mesh stays well within Quest 1 triangle budgets.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

use glam::{Mat4, Quat, Vec3};

use crate::mesh::{Look, Mesh, Vertex};

/// Builds a frustum (tapered cylinder) around `+Y` from `y0` (`r0`) to
/// `y1` (`r1`), with outward-facing CCW triangles and accurate normals.
fn frustum(
    r0: f32,
    r1: f32,
    y0: f32,
    y1: f32,
    segments: u32,
    cap_bot: bool,
    cap_top: bool,
) -> Mesh {
    let mut m = Mesh::default();
    let dy = y1 - y0;
    let slope_y = r0 - r1;
    let around = |k: u32| {
        let a = k as f32 / segments as f32 * TAU;
        Vec3::new(a.cos(), 0.0, -a.sin())
    };
    let mut push = |p: Vec3, n: Vec3| -> u32 {
        m.vertices.push(Vertex {
            pos: p.to_array(),
            normal: n.to_array(),
            color: [255, 255, 255, Look::Plain as u8],
        });
        m.vertices.len() as u32 - 1
    };

    for k in 0..segments {
        let (a, b) = (around(k), around(k + 1));
        let na = (a * dy + Vec3::Y * slope_y).normalize_or(a);
        let nb = (b * dy + Vec3::Y * slope_y).normalize_or(b);
        let p00 = a * r0 + Vec3::Y * y0;
        let p10 = b * r0 + Vec3::Y * y0;
        let p11 = b * r1 + Vec3::Y * y1;
        let p01 = a * r1 + Vec3::Y * y1;

        if r1 <= 1e-5 {
            let apex = Vec3::Y * y1;
            let n = (p10 - p00).cross(apex - p00).normalize_or(na);
            let i0 = push(p00, n);
            let i1 = push(p10, n);
            let i2 = push(apex, n);
            m.indices.extend([i0, i1, i2]);
        } else if r0 <= 1e-5 {
            let apex = Vec3::Y * y0;
            let n = (p11 - apex).cross(p01 - apex).normalize_or(na);
            let i0 = push(apex, n);
            let i1 = push(p11, n);
            let i2 = push(p01, n);
            m.indices.extend([i0, i1, i2]);
        } else {
            let i = [push(p00, na), push(p10, nb), push(p11, nb), push(p01, na)];
            m.indices.extend([i[0], i[1], i[2], i[0], i[2], i[3]]);
        }
    }
    if cap_top && r1 > 1e-5 {
        m.append(&Mesh::disc(r1, y1, false, segments));
    }
    if cap_bot && r0 > 1e-5 {
        m.append(&Mesh::disc(r0, y0, true, segments));
    }
    m
}

/// Builds a closed frustum with both end caps.
fn closed_frustum(r0: f32, r1: f32, y0: f32, y1: f32, segments: u32) -> Mesh {
    frustum(r0, r1, y0, y1, segments, true, true)
}

/// Builds a double-cone diamond around `+Y`, widest (`radius`) at `y_mid`,
/// tapering to points at `y_bot` and `y_top`.
fn diamond(radius: f32, y_bot: f32, y_mid: f32, y_top: f32, segments: u32) -> Mesh {
    let mut m = frustum(0.0, radius, y_bot, y_mid, segments, false, false);
    m.append(&frustum(radius, 0.0, y_mid, y_top, segments, false, false));
    m
}

/// Builds a hollow cylindrical shroud ring centered at `y = 0` with outer radius
/// `r_out`, inner radius `r_in`, and total height `height`.
fn shroud_ring(r_in: f32, r_out: f32, height: f32, segments: u32) -> Mesh {
    let hy = 0.5 * height;
    let mut m = Mesh::tube(r_out, -hy, hy, segments);
    m.append(&Mesh::tube(r_in, -hy, hy, segments).flipped());
    m.append(&Mesh::annulus(r_in, r_out, hy, false, segments));
    m.append(&Mesh::annulus(r_in, r_out, -hy, true, segments));
    m
}

/// Maren's torso (friendly mountain ridge keeper): boots, trousers, layered
/// alpine parka coat, cozy scarf, shoulder strap, and leather field satchel.
/// Grounded at `y = 0.0`, collar at `y = 1.36`, facing `-Z`.
pub fn maren_torso() -> Mesh {
    let coat = [48, 108, 92]; // deep pine-teal parka
    let coat_trim = [212, 168, 96]; // warm ochre trim
    let trousers = [58, 66, 78]; // slate hiking trousers
    let boots = [82, 54, 38]; // sturdy brown leather boots
    let scarf = [205, 84, 58]; // warm rust-terracotta scarf
    let satchel = [132, 82, 46]; // tan leather field satchel
    let brass = [214, 178, 86];

    let mut m = Mesh::default();

    // Boots & legs (standing comfortably grounded at y = 0).
    for side in [-1.0_f32, 1.0] {
        let x = side * 0.11;
        // Boot sole and upper.
        m.append(
            &Mesh::cuboid(Vec3::new(0.06, 0.045, 0.10))
                .transformed(Mat4::from_translation(Vec3::new(x, 0.045, -0.02)))
                .painted(boots, Look::Plain),
        );
        // Trouser leg.
        m.append(
            &Mesh::cylinder(0.062, 0.62, 8)
                .transformed(Mat4::from_translation(Vec3::new(x, 0.39, 0.0)))
                .painted(trousers, Look::Plain),
        );
    }

    // Flared parka skirt & waist belt.
    m.append(
        &closed_frustum(0.22, 0.18, 0.64, 0.90, 10)
            .transformed(Mat4::from_scale(Vec3::new(1.05, 1.0, 0.78)))
            .painted(coat, Look::Plain),
    );
    // Upper torso parka.
    m.append(
        &closed_frustum(0.185, 0.215, 0.88, 1.32, 10)
            .transformed(Mat4::from_scale(Vec3::new(1.1, 1.0, 0.76)))
            .painted(coat, Look::Plain),
    );
    // Warm ochre coat hem & vertical front placket.
    m.append(
        &Mesh::cuboid(Vec3::new(0.03, 0.31, 0.02))
            .transformed(Mat4::from_translation(Vec3::new(0.0, 0.98, -0.155)))
            .painted(coat_trim, Look::Plain),
    );
    m.append(
        &Mesh::cylinder(0.21, 0.045, 10)
            .transformed(Mat4::from_scale_rotation_translation(
                Vec3::new(1.06, 1.0, 0.79),
                Quat::IDENTITY,
                Vec3::new(0.0, 0.66, 0.0),
            ))
            .painted(coat_trim, Look::Plain),
    );

    // Cozy wrapped scarf around the collar + hanging tail in front.
    m.append(
        &Mesh::cylinder(0.145, 0.095, 10)
            .transformed(Mat4::from_translation(Vec3::new(0.0, 1.33, 0.0)))
            .painted(scarf, Look::Plain),
    );
    m.append(
        &Mesh::cuboid(Vec3::new(0.042, 0.15, 0.022))
            .transformed(Mat4::from_rotation_translation(
                Quat::from_rotation_z(0.14),
                Vec3::new(-0.075, 1.18, -0.155),
            ))
            .painted(scarf, Look::Plain),
    );

    // Diagonal leather strap & hip satchel on the right hip.
    m.append(
        &Mesh::cuboid(Vec3::new(0.024, 0.28, 0.015))
            .transformed(Mat4::from_rotation_translation(
                Quat::from_rotation_z(-0.58),
                Vec3::new(0.01, 1.05, -0.16),
            ))
            .painted(satchel, Look::Plain),
    );
    m.append(
        &Mesh::cuboid(Vec3::new(0.055, 0.105, 0.115))
            .transformed(Mat4::from_translation(Vec3::new(0.225, 0.80, 0.01)))
            .painted(satchel, Look::Wood),
    );
    // Brass satchel clasp.
    m.append(
        &Mesh::cuboid(Vec3::new(0.014, 0.022, 0.026))
            .transformed(Mat4::from_translation(Vec3::new(0.28, 0.81, 0.01)))
            .painted(brass, Look::Metal),
    );

    m
}

/// Maren's head: warm stylized face, friendly eyes, cozy knit/field cap with
/// brim, zero uncanny detail. Neck pivot at `(0, 0, 0)`, facing `-Z`.
pub fn maren_head() -> Mesh {
    let skin = [232, 188, 152];
    let cheek = [226, 158, 134];
    let hair = [98, 66, 44];
    let cap = [196, 82, 56]; // warm mountain-red cap
    let cap_brim = [72, 62, 58];
    let eye_dark = [36, 38, 46];
    let smile_col = [156, 86, 72];

    let mut m = Mesh::default();

    // Neck.
    m.append(
        &Mesh::cylinder(0.052, 0.09, 8)
            .transformed(Mat4::from_translation(Vec3::new(0.0, 0.04, 0.0)))
            .painted(skin, Look::Plain),
    );
    // Warm stylized head sphere.
    m.append(
        &Mesh::sphere(0.125, 6, 10)
            .transformed(Mat4::from_scale_rotation_translation(
                Vec3::new(0.96, 1.04, 0.98),
                Quat::IDENTITY,
                Vec3::new(0.0, 0.175, 0.0),
            ))
            .painted(skin, Look::Plain),
    );
    // Stylized side hair tufts & back bun.
    m.append(
        &Mesh::sphere(0.055, 4, 6)
            .transformed(Mat4::from_translation(Vec3::new(0.0, 0.16, 0.115)))
            .painted(hair, Look::Plain),
    );
    for side in [-1.0_f32, 1.0] {
        // Simple stylized ear.
        m.append(
            &Mesh::sphere(0.024, 3, 6)
                .transformed(Mat4::from_translation(Vec3::new(side * 0.118, 0.165, 0.01)))
                .painted(skin, Look::Plain),
        );
        // Friendly bright-spotted dark eyes (stylized, approachable).
        m.append(
            &Mesh::sphere(0.015, 4, 6)
                .transformed(Mat4::from_translation(Vec3::new(
                    side * 0.044,
                    0.19,
                    -0.114,
                )))
                .painted(eye_dark, Look::Plain),
        );
        // Subtle warm cheek dot.
        m.append(
            &Mesh::sphere(0.014, 3, 6)
                .transformed(Mat4::from_scale_rotation_translation(
                    Vec3::new(1.2, 0.7, 0.5),
                    Quat::IDENTITY,
                    Vec3::new(side * 0.068, 0.155, -0.104),
                ))
                .painted(cheek, Look::Plain),
        );
    }
    // Small friendly nose & smile bar.
    m.append(
        &Mesh::sphere(0.014, 3, 6)
            .transformed(Mat4::from_translation(Vec3::new(0.0, 0.168, -0.125)))
            .painted(skin, Look::Plain),
    );
    m.append(
        &Mesh::cuboid(Vec3::new(0.032, 0.007, 0.008))
            .transformed(Mat4::from_translation(Vec3::new(0.0, 0.128, -0.114)))
            .painted(smile_col, Look::Plain),
    );

    // Mountain ranger cap crown, visor brim, and top button.
    m.append(
        &closed_frustum(0.132, 0.095, 0.23, 0.325, 10)
            .transformed(Mat4::from_rotation_translation(
                Quat::from_rotation_x(0.08),
                Vec3::new(0.0, 0.0, 0.005),
            ))
            .painted(cap, Look::Plain),
    );
    m.append(
        &Mesh::cuboid(Vec3::new(0.11, 0.012, 0.075))
            .transformed(Mat4::from_rotation_translation(
                Quat::from_rotation_x(0.12),
                Vec3::new(0.0, 0.235, -0.115),
            ))
            .painted(cap_brim, Look::Plain),
    );
    m.append(
        &Mesh::sphere(0.022, 4, 6)
            .transformed(Mat4::from_translation(Vec3::new(0.0, 0.335, 0.01)))
            .painted([235, 224, 198], Look::Plain),
    );

    m
}

/// Maren's pivoting arm segment (coat sleeve, cuff, and stylized gloved hand).
/// Pivots at the shoulder `(0, 0, 0)` and hangs downward along `-Y` (`~0.54 m`).
pub fn maren_arm() -> Mesh {
    let coat = [48, 108, 92];
    let cuff = [212, 168, 96];
    let glove = [94, 66, 48];

    let mut m = Mesh::default();
    // Shoulder cap.
    m.append(&Mesh::sphere(0.056, 4, 6).painted(coat, Look::Plain));
    // Upper sleeve.
    m.append(
        &Mesh::cylinder(0.048, 0.24, 8)
            .transformed(Mat4::from_translation(Vec3::new(0.0, -0.13, 0.0)))
            .painted(coat, Look::Plain),
    );
    // Forearm slightly angled forward toward -Z.
    m.append(
        &Mesh::cylinder(0.042, 0.22, 8)
            .transformed(Mat4::from_rotation_translation(
                Quat::from_rotation_x(0.16),
                Vec3::new(0.0, -0.34, -0.018),
            ))
            .painted(coat, Look::Plain),
    );
    // Cuff.
    m.append(
        &Mesh::cylinder(0.045, 0.04, 8)
            .transformed(Mat4::from_rotation_translation(
                Quat::from_rotation_x(0.16),
                Vec3::new(0.0, -0.45, -0.036),
            ))
            .painted(cuff, Look::Plain),
    );
    // Stylized mitten/gloved hand.
    m.append(
        &Mesh::cuboid(Vec3::new(0.035, 0.052, 0.028))
            .transformed(Mat4::from_rotation_translation(
                Quat::from_rotation_x(0.16),
                Vec3::new(0.0, -0.515, -0.046),
            ))
            .painted(glove, Look::Plain),
    );
    m
}

/// Tinker-7's torso (friendly non-human maintenance robot): sturdy wheeled
/// tripod pedestal, rounded industrial amber-and-slate chassis, tool belt,
/// chest charge readout, and rear battery pack. Grounded at `y = 0.0`,
/// neck at `y = 1.02`, facing `-Z`.
pub fn tinker_torso() -> Mesh {
    let chassis = [222, 164, 52]; // cheerful industrial amber-gold
    let metal = [88, 98, 112]; // brushed steel trim
    let dark_metal = [48, 54, 64];
    let belt = [62, 74, 86];
    let cyan = [86, 232, 255];

    let mut m = Mesh::default();

    // Wheeled maintenance base + central drive column (grounded at y = 0).
    m.append(&closed_frustum(0.24, 0.17, 0.05, 0.22, 12).painted(dark_metal, Look::Metal));
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU + FRAC_PI_2;
        let p = Vec3::new(a.cos() * 0.20, 0.05, -a.sin() * 0.20);
        m.append(
            &Mesh::cylinder(0.05, 0.05, 8)
                .transformed(Mat4::from_rotation_translation(
                    Quat::from_rotation_y(a) * Quat::from_rotation_z(FRAC_PI_2),
                    p,
                ))
                .painted(metal, Look::Metal),
        );
    }
    // Telescoping waist column.
    m.append(
        &Mesh::cylinder(0.085, 0.34, 10)
            .transformed(Mat4::from_translation(Vec3::new(0.0, 0.38, 0.0)))
            .painted(metal, Look::Metal),
    );

    // Rounded barrel-like industrial torso chassis.
    m.append(&closed_frustum(0.18, 0.22, 0.52, 0.84, 12).painted(chassis, Look::Metal));
    m.append(&closed_frustum(0.22, 0.16, 0.84, 0.99, 12).painted(chassis, Look::Metal));
    // Chest diagnostic plate & glowing cyan charge indicator bar.
    m.append(
        &Mesh::cuboid(Vec3::new(0.105, 0.075, 0.02))
            .transformed(Mat4::from_translation(Vec3::new(0.0, 0.78, -0.205)))
            .painted(dark_metal, Look::Metal),
    );
    m.append(
        &Mesh::cuboid(Vec3::new(0.075, 0.018, 0.01))
            .transformed(Mat4::from_translation(Vec3::new(0.0, 0.78, -0.224)))
            .painted(cyan, Look::Glow),
    );

    // Utility tool belt & pouches around the lower chassis.
    m.append(
        &Mesh::cylinder(0.205, 0.065, 12)
            .transformed(Mat4::from_translation(Vec3::new(0.0, 0.59, 0.0)))
            .painted(belt, Look::Plain),
    );
    for side in [-1.0_f32, 1.0] {
        m.append(
            &Mesh::cuboid(Vec3::new(0.042, 0.052, 0.055))
                .transformed(Mat4::from_translation(Vec3::new(side * 0.215, 0.59, -0.05)))
                .painted(metal, Look::Metal),
        );
    }

    // Rear battery pack with glowing status strip.
    m.append(
        &Mesh::cuboid(Vec3::new(0.115, 0.145, 0.075))
            .transformed(Mat4::from_translation(Vec3::new(0.0, 0.76, 0.225)))
            .painted(dark_metal, Look::Metal),
    );
    m.append(
        &Mesh::cuboid(Vec3::new(0.02, 0.095, 0.012))
            .transformed(Mat4::from_translation(Vec3::new(0.0, 0.76, 0.302)))
            .painted([110, 245, 155], Look::Glow),
    );

    m
}

/// Tinker-7's head: domed industrial visor head with glowing cyan optic eyes
/// and a friendly antenna. Neck pivot at `(0, 0, 0)`, facing `-Z`.
pub fn tinker_head() -> Mesh {
    let shell = [228, 172, 58];
    let metal = [88, 98, 112];
    let visor = [26, 34, 46];
    let optic = [90, 240, 255];

    let mut m = Mesh::default();

    // Ribbed neck joint.
    m.append(
        &Mesh::cylinder(0.058, 0.075, 10)
            .transformed(Mat4::from_translation(Vec3::new(0.0, 0.035, 0.0)))
            .painted(metal, Look::Metal),
    );
    // Domed robot head shell.
    m.append(
        &Mesh::sphere(0.145, 7, 12)
            .transformed(Mat4::from_scale_rotation_translation(
                Vec3::new(1.08, 0.92, 1.0),
                Quat::IDENTITY,
                Vec3::new(0.0, 0.165, 0.0),
            ))
            .painted(shell, Look::Metal),
    );
    // Recessed dark visor faceplate on front (-Z).
    m.append(
        &Mesh::cuboid(Vec3::new(0.118, 0.068, 0.03))
            .transformed(Mat4::from_translation(Vec3::new(0.0, 0.168, -0.125)))
            .painted(visor, Look::Plain),
    );
    // Two glowing cyan optic eyes.
    for side in [-1.0_f32, 1.0] {
        m.append(
            &Mesh::cylinder(0.026, 0.018, 10)
                .transformed(Mat4::from_rotation_translation(
                    Quat::from_rotation_x(FRAC_PI_2),
                    Vec3::new(side * 0.052, 0.172, -0.156),
                ))
                .painted(optic, Look::Glow),
        );
        // Side audio-sensor ear pods.
        m.append(
            &Mesh::cylinder(0.036, 0.04, 8)
                .transformed(Mat4::from_rotation_translation(
                    Quat::from_rotation_z(FRAC_PI_2),
                    Vec3::new(side * 0.162, 0.165, 0.0),
                ))
                .painted(metal, Look::Metal),
        );
    }
    // Antenna stalk & glowing cyan tip beacon.
    m.append(
        &Mesh::cylinder(0.009, 0.14, 6)
            .transformed(Mat4::from_rotation_translation(
                Quat::from_rotation_z(-0.18),
                Vec3::new(0.045, 0.34, 0.01),
            ))
            .painted(metal, Look::Metal),
    );
    m.append(
        &Mesh::sphere(0.022, 5, 8)
            .transformed(Mat4::from_translation(Vec3::new(0.058, 0.415, 0.01)))
            .painted(optic, Look::Glow),
    );

    m
}

/// Tinker-7's articulated manipulator arm with shoulder joint, twin strut,
/// forearm housing, and friendly two-prong clamp. Pivots at `(0, 0, 0)`.
pub fn tinker_arm() -> Mesh {
    let chassis = [222, 164, 52];
    let metal = [92, 102, 116];
    let clamp = [56, 62, 74];

    let mut m = Mesh::default();
    // Shoulder ball joint.
    m.append(&Mesh::sphere(0.048, 5, 8).painted(metal, Look::Metal));
    // Upper arm strut.
    m.append(
        &Mesh::cylinder(0.026, 0.19, 8)
            .transformed(Mat4::from_translation(Vec3::new(0.0, -0.11, 0.0)))
            .painted(metal, Look::Metal),
    );
    // Elbow hinge drum.
    m.append(
        &Mesh::cylinder(0.034, 0.06, 8)
            .transformed(Mat4::from_rotation_translation(
                Quat::from_rotation_z(FRAC_PI_2),
                Vec3::new(0.0, -0.22, 0.0),
            ))
            .painted(chassis, Look::Metal),
    );
    // Forearm housing angled slightly forward.
    m.append(
        &Mesh::cuboid(Vec3::new(0.032, 0.095, 0.034))
            .transformed(Mat4::from_rotation_translation(
                Quat::from_rotation_x(0.22),
                Vec3::new(0.0, -0.32, -0.022),
            ))
            .painted(chassis, Look::Metal),
    );
    // Friendly two-prong manipulator clamp.
    for side in [-1.0_f32, 1.0] {
        m.append(
            &Mesh::cuboid(Vec3::new(0.011, 0.048, 0.018))
                .transformed(Mat4::from_rotation_translation(
                    Quat::from_rotation_x(0.22) * Quat::from_rotation_z(side * 0.25),
                    Vec3::new(side * 0.028, -0.44, -0.048),
                ))
                .painted(clamp, Look::Metal),
        );
    }
    m
}

/// Layered bright orange/yellow [`Look::Glow`] flame spire for campfires,
/// fire arrows, braziers, and beacons. Base at `y = 0.0`, rising to `y = 0.34`.
pub fn flame_mesh() -> Mesh {
    let mut m = Mesh::default();
    // Outer deep-orange flame tongue.
    m.append(&diamond(0.11, 0.0, 0.09, 0.34, 6).painted([255, 102, 24], Look::Glow));
    // Secondary tilted amber lick.
    m.append(
        &diamond(0.075, 0.02, 0.11, 0.29, 5)
            .transformed(Mat4::from_rotation_translation(
                Quat::from_rotation_z(0.22),
                Vec3::new(0.035, 0.0, 0.02),
            ))
            .painted([255, 152, 34], Look::Glow),
    );
    // Bright yellow-white inner core.
    m.append(&diamond(0.058, 0.015, 0.075, 0.21, 5).painted([255, 232, 110], Look::Glow));
    m
}

/// Unmanned quad-rotor security drone with rotor shroud rings and a central
/// front sensor eye. Clearly a mechanical quad-rotor, centered at `(0, 0, 0)`,
/// facing `-Z`, ~0.62 m span.
pub fn drone_mesh() -> Mesh {
    let hull = [64, 72, 84];
    let trim = [184, 76, 48];
    let shroud = [46, 52, 62];
    let blade = [165, 195, 215];
    let eye = [255, 148, 48];

    let mut m = Mesh::default();

    // Compact angular central machine core.
    m.append(&Mesh::cuboid(Vec3::new(0.11, 0.055, 0.13)).painted(hull, Look::Metal));
    m.append(
        &Mesh::cuboid(Vec3::new(0.085, 0.022, 0.095))
            .transformed(Mat4::from_translation(Vec3::new(0.0, 0.068, 0.0)))
            .painted(trim, Look::Plain),
    );

    // Central front optical sensor eye (-Z) with dark lens bezel.
    m.append(
        &Mesh::cylinder(0.044, 0.025, 10)
            .transformed(Mat4::from_rotation_translation(
                Quat::from_rotation_x(FRAC_PI_2),
                Vec3::new(0.0, -0.005, -0.135),
            ))
            .painted(shroud, Look::Metal),
    );
    m.append(
        &Mesh::sphere(0.032, 5, 8)
            .transformed(Mat4::from_translation(Vec3::new(0.0, -0.005, -0.148)))
            .painted(eye, Look::Glow),
    );

    // 4 diagonal arms with ducted rotor shroud rings & thin rotor discs.
    for (sx, sz) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let tip = Vec3::new(sx * 0.23, 0.02, sz * 0.23);
        let yaw = (-sz).atan2(sx);
        // Strut arm from center to shroud.
        m.append(
            &Mesh::cuboid(Vec3::new(0.14, 0.016, 0.02))
                .transformed(Mat4::from_rotation_translation(
                    Quat::from_rotation_y(yaw),
                    tip * 0.48,
                ))
                .painted(hull, Look::Metal),
        );
        // Rotor shroud ring.
        m.append(
            &shroud_ring(0.095, 0.118, 0.042, 10)
                .transformed(Mat4::from_translation(tip))
                .painted(shroud, Look::Metal),
        );
        // Rotor hub & motion-blur flat disc.
        m.append(
            &Mesh::cylinder(0.022, 0.032, 6)
                .transformed(Mat4::from_translation(tip))
                .painted(trim, Look::Metal),
        );
        m.append(
            &Mesh::cylinder(0.088, 0.006, 8)
                .transformed(Mat4::from_translation(tip + Vec3::Y * 0.006))
                .painted(blade, Look::Plain),
        );
    }

    m
}

/// Larger unmanned heavy carrier drone frame (~1.9 m wide, ~1.25 m long)
/// with armored twin-boom airframe, 4 heavy lift ducted thrusters, and hazard
/// stripes. Centered at `(0, 0, 0)`, facing `-Z`.
pub fn carrier_mesh() -> Mesh {
    let armor = [56, 64, 76];
    let frame = [84, 92, 106];
    let hazard = [226, 168, 42];
    let nav = [82, 224, 255];

    let mut m = Mesh::default();

    // Central armored chassis hull.
    m.append(&Mesh::cuboid(Vec3::new(0.42, 0.16, 0.44)).painted(armor, Look::Metal));
    // Upper sensor spine.
    m.append(
        &Mesh::cuboid(Vec3::new(0.24, 0.085, 0.34))
            .transformed(Mat4::from_translation(Vec3::new(0.0, 0.22, 0.02)))
            .painted(frame, Look::Metal),
    );
    // Hazard yellow industrial stripes along sides of hull.
    for side in [-1.0_f32, 1.0] {
        m.append(
            &Mesh::cuboid(Vec3::new(0.02, 0.055, 0.38))
                .transformed(Mat4::from_translation(Vec3::new(side * 0.43, 0.02, 0.0)))
                .painted(hazard, Look::Plain),
        );
        // Heavy outer thruster boom.
        m.append(
            &Mesh::cuboid(Vec3::new(0.22, 0.055, 0.075))
                .transformed(Mat4::from_translation(Vec3::new(side * 0.58, 0.04, 0.0)))
                .painted(frame, Look::Metal),
        );
        m.append(
            &Mesh::cuboid(Vec3::new(0.065, 0.06, 0.48))
                .transformed(Mat4::from_translation(Vec3::new(side * 0.78, 0.04, 0.0)))
                .painted(armor, Look::Metal),
        );
    }

    // 4 heavy lift ducted rotor shrouds at the boom ends.
    for sx in [-1.0_f32, 1.0] {
        for sz in [-1.0_f32, 1.0] {
            let pos = Vec3::new(sx * 0.78, 0.04, sz * 0.48);
            m.append(
                &shroud_ring(0.17, 0.215, 0.11, 10)
                    .transformed(Mat4::from_translation(pos))
                    .painted(armor, Look::Metal),
            );
            m.append(
                &Mesh::cylinder(0.045, 0.08, 6)
                    .transformed(Mat4::from_translation(pos))
                    .painted(hazard, Look::Metal),
            );
        }
    }

    // Glowing front navigation strip (-Z) so heading is unmistakable.
    m.append(
        &Mesh::cuboid(Vec3::new(0.24, 0.032, 0.02))
            .transformed(Mat4::from_translation(Vec3::new(0.0, 0.04, -0.45)))
            .painted(nav, Look::Glow),
    );

    m
}

/// Glowing amber/red target core for carrier weak points and puzzle targets.
/// Centered at `(0, 0, 0)`, ~0.16 m radius.
pub fn weak_point_mesh() -> Mesh {
    let mut m = Mesh::default();
    // Bright amber-gold inner core.
    m.append(&Mesh::sphere(0.105, 6, 10).painted([255, 190, 56], Look::Glow));
    // Outer crimson-orange energy fins / cage.
    for k in 0..3 {
        let rot = match k {
            0 => Quat::IDENTITY,
            1 => Quat::from_rotation_x(FRAC_PI_2),
            _ => Quat::from_rotation_z(FRAC_PI_2),
        };
        m.append(
            &shroud_ring(0.125, 0.155, 0.024, 10)
                .transformed(Mat4::from_quat(rot))
                .painted([255, 76, 42], Look::Glow),
        );
    }
    m
}

/// Glowing electric cyan/purple stun orb projectile fired by drones.
/// Centered at `(0, 0, 0)`, ~0.13 m radius.
pub fn stun_orb_mesh() -> Mesh {
    let mut m = Mesh::default();
    // Electric cyan plasma core.
    m.append(&Mesh::sphere(0.088, 6, 10).painted([82, 240, 255], Look::Glow));
    // Two crossed electric-violet energy rings.
    m.append(
        &shroud_ring(0.108, 0.132, 0.018, 10)
            .transformed(Mat4::from_rotation_x(FRAC_PI_4))
            .painted([190, 96, 255], Look::Glow),
    );
    m.append(
        &shroud_ring(0.108, 0.132, 0.018, 10)
            .transformed(Mat4::from_rotation_z(-FRAC_PI_4))
            .painted([150, 120, 255], Look::Glow),
    );
    m
}

/// Compact 3-pip arc/bar unit for the player's wrist shield indicator.
/// Centered at `(0, 0, 0)`, ~0.11 m wide along `X`, facing `+Y`.
pub fn wrist_shield_mesh() -> Mesh {
    let base_col = [42, 48, 60];
    let pip_col = [78, 224, 255];

    let mut m = Mesh::default();
    // Curved-look 3-segment dark metal housing.
    for (i, angle) in [-0.24_f32, 0.0, 0.24].into_iter().enumerate() {
        let offset = (i as f32 - 1.0) * 0.036;
        let lift = if i == 1 { 0.004 } else { 0.0 };
        let xf = Mat4::from_rotation_translation(
            Quat::from_rotation_z(-angle),
            Vec3::new(offset, lift, 0.0),
        );
        m.append(
            &Mesh::cuboid(Vec3::new(0.017, 0.006, 0.016))
                .transformed(xf)
                .painted(base_col, Look::Metal),
        );
        // Glowing shield pip on top (+Y).
        m.append(
            &Mesh::cuboid(Vec3::new(0.013, 0.005, 0.011))
                .transformed(xf * Mat4::from_translation(Vec3::new(0.0, 0.007, 0.0)))
                .painted(pip_col, Look::Glow),
        );
    }
    m
}

/// Friendly alpine supply glider silhouette for Beacon Ridge victory.
/// Centered at `(0, 0, 0)`, facing `-Z`, ~2.8 m wingspan, ~1.7 m long.
pub fn glider_mesh() -> Mesh {
    let body = [238, 240, 244];
    let blue = [56, 126, 204];
    let tip = [236, 108, 42];
    let canopy = [64, 98, 134];
    let crate_wood = [176, 128, 76];

    let mut m = Mesh::default();

    // Forward nose cone (-Z) and main fuselage.
    m.append(
        &closed_frustum(0.16, 0.0, 0.0, 0.48, 8)
            .transformed(Mat4::from_rotation_translation(
                Quat::from_rotation_x(-FRAC_PI_2),
                Vec3::new(0.0, 0.0, -0.34),
            ))
            .painted(body, Look::Plain),
    );
    m.append(&Mesh::cuboid(Vec3::new(0.15, 0.14, 0.34)).painted(body, Look::Plain));
    // Tinted panoramic glider canopy.
    m.append(
        &Mesh::cuboid(Vec3::new(0.12, 0.08, 0.22))
            .transformed(Mat4::from_translation(Vec3::new(0.0, 0.13, -0.14)))
            .painted(canopy, Look::Metal),
    );
    // Tapered rear tail boom (+Z).
    m.append(
        &closed_frustum(0.14, 0.045, 0.0, 0.88, 8)
            .transformed(Mat4::from_rotation_translation(
                Quat::from_rotation_x(FRAC_PI_2),
                Vec3::new(0.0, 0.03, 0.30),
            ))
            .painted(blue, Look::Plain),
    );
    // Strapped wooden supply pod beneath the fuselage.
    m.append(
        &Mesh::cuboid(Vec3::new(0.11, 0.085, 0.22))
            .transformed(Mat4::from_translation(Vec3::new(0.0, -0.20, -0.02)))
            .painted(crate_wood, Look::Wood),
    );

    // High alpine wings with gentle dihedral and bright rescue-orange wingtips.
    for side in [-1.0_f32, 1.0] {
        m.append(
            &Mesh::cuboid(Vec3::new(0.58, 0.022, 0.22))
                .transformed(Mat4::from_rotation_translation(
                    Quat::from_rotation_z(side * 0.06),
                    Vec3::new(side * 0.62, 0.18, -0.04),
                ))
                .painted(body, Look::Plain),
        );
        m.append(
            &Mesh::cuboid(Vec3::new(0.18, 0.022, 0.19))
                .transformed(Mat4::from_rotation_translation(
                    Quat::from_rotation_z(side * 0.10),
                    Vec3::new(side * 1.32, 0.23, -0.02),
                ))
                .painted(tip, Look::Plain),
        );
        // Glowing wingtip beacon light.
        m.append(
            &Mesh::sphere(0.028, 4, 6)
                .transformed(Mat4::from_translation(Vec3::new(side * 1.48, 0.25, -0.02)))
                .painted([255, 240, 180], Look::Glow),
        );
    }

    // Tailplane (horizontal stabilizer + vertical fin).
    m.append(
        &Mesh::cuboid(Vec3::new(0.42, 0.016, 0.11))
            .transformed(Mat4::from_translation(Vec3::new(0.0, 0.08, 1.10)))
            .painted(body, Look::Plain),
    );
    m.append(
        &Mesh::cuboid(Vec3::new(0.018, 0.22, 0.14))
            .transformed(Mat4::from_rotation_translation(
                Quat::from_rotation_x(-0.18),
                Vec3::new(0.0, 0.22, 1.08),
            ))
            .painted(tip, Look::Plain),
    );

    m
}

/// Stone-and-metal portal archway frame for hub portals (~2.2 m wide, ~2.65 m
/// tall), grounded at `y = 0.0` in the XY plane.
pub fn portal_arch_mesh() -> Mesh {
    let stone = [118, 124, 134];
    let dark_stone = [84, 90, 100];
    let metal = [66, 74, 86];
    let glow = [210, 234, 255];

    let mut m = Mesh::default();

    // Left and right stepped plinths, stone pillars, and metal bands.
    for side in [-1.0_f32, 1.0] {
        let x = side * 0.98;
        // Stepped base plinth.
        m.append(
            &Mesh::cuboid(Vec3::new(0.26, 0.14, 0.28))
                .transformed(Mat4::from_translation(Vec3::new(x, 0.14, 0.0)))
                .painted(dark_stone, Look::Wall),
        );
        // Main vertical stone column.
        m.append(
            &Mesh::cuboid(Vec3::new(0.18, 1.02, 0.20))
                .transformed(Mat4::from_translation(Vec3::new(x, 1.24, 0.0)))
                .painted(stone, Look::Wall),
        );
        // Decorative metal clamping bands.
        for y in [0.65_f32, 1.55, 2.18] {
            m.append(
                &Mesh::cuboid(Vec3::new(0.205, 0.045, 0.225))
                    .transformed(Mat4::from_translation(Vec3::new(x, y, 0.0)))
                    .painted(metal, Look::Metal),
            );
        }
        // Inner glowing portal jamb strip.
        m.append(
            &Mesh::cuboid(Vec3::new(0.022, 0.98, 0.04))
                .transformed(Mat4::from_translation(Vec3::new(side * 0.785, 1.22, 0.0)))
                .painted(glow, Look::Glow),
        );
        // Angled upper shoulder voussoir block.
        m.append(
            &Mesh::cuboid(Vec3::new(0.32, 0.16, 0.22))
                .transformed(Mat4::from_rotation_translation(
                    Quat::from_rotation_z(side * -0.42),
                    Vec3::new(side * 0.72, 2.38, 0.0),
                ))
                .painted(stone, Look::Wall),
        );
    }

    // Horizontal lintel beam & proud central keystone.
    m.append(
        &Mesh::cuboid(Vec3::new(0.74, 0.16, 0.22))
            .transformed(Mat4::from_translation(Vec3::new(0.0, 2.52, 0.0)))
            .painted(stone, Look::Wall),
    );
    m.append(
        &Mesh::cuboid(Vec3::new(0.20, 0.21, 0.26))
            .transformed(Mat4::from_translation(Vec3::new(0.0, 2.54, 0.0)))
            .painted(metal, Look::Metal),
    );
    // Top inner glowing arch strip.
    m.append(
        &Mesh::cuboid(Vec3::new(0.76, 0.022, 0.04))
            .transformed(Mat4::from_translation(Vec3::new(0.0, 2.34, 0.0)))
            .painted(glow, Look::Glow),
    );

    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn char_meshes_valid_and_within_budget() {
        let meshes: [(&str, Mesh); 14] = [
            ("maren_torso", maren_torso()),
            ("maren_head", maren_head()),
            ("maren_arm", maren_arm()),
            ("tinker_torso", tinker_torso()),
            ("tinker_head", tinker_head()),
            ("tinker_arm", tinker_arm()),
            ("flame_mesh", flame_mesh()),
            ("drone_mesh", drone_mesh()),
            ("carrier_mesh", carrier_mesh()),
            ("weak_point_mesh", weak_point_mesh()),
            ("stun_orb_mesh", stun_orb_mesh()),
            ("wrist_shield_mesh", wrist_shield_mesh()),
            ("glider_mesh", glider_mesh()),
            ("portal_arch_mesh", portal_arch_mesh()),
        ];

        for (name, m) in &meshes {
            assert!(!m.indices.is_empty(), "{name}: empty index buffer");
            assert!(
                m.indices.len().is_multiple_of(3),
                "{name}: indices not multiple of 3"
            );
            let tris = m.indices.len() / 3;
            assert!(
                tris < 1500,
                "{name}: triangle count {tris} exceeds 1500 Quest 1 budget"
            );
            for t in m.indices.chunks(3) {
                for &idx in t {
                    assert!(
                        (idx as usize) < m.vertices.len(),
                        "{name}: index {idx} out of bounds ({})",
                        m.vertices.len()
                    );
                }
                let v = [t[0], t[1], t[2]].map(|i| Vec3::from(m.vertices[i as usize].pos));
                let face = (v[1] - v[0]).cross(v[2] - v[0]);
                let n = Vec3::from(m.vertices[t[0] as usize].normal);
                assert!(
                    face.dot(n) >= -1e-6,
                    "{name}: triangle winding {face:?} disagrees with normal {n:?}"
                );
            }
        }

        // Combined character budgets (< 1500 tris for full character: torso + head + 2 arms).
        let maren_tris = (maren_torso().indices.len()
            + maren_head().indices.len()
            + 2 * maren_arm().indices.len())
            / 3;
        let tinker_tris = (tinker_torso().indices.len()
            + tinker_head().indices.len()
            + 2 * tinker_arm().indices.len())
            / 3;
        assert!(
            maren_tris < 1500,
            "Maren full character {maren_tris} tris >= 1500"
        );
        assert!(
            tinker_tris < 1500,
            "Tinker-7 full character {tinker_tris} tris >= 1500"
        );
    }
}
