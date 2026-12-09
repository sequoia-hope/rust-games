//! Procedural outdoor environments, terrain, foliage, firelight vertex tint,
//! and per-area lighting/fog presets (Task E1).
//!
//! Each outdoor minigame area (`BeaconRidge` and `RelayDepot`) compiles its
//! entire static backdrop — sculpted heightfield, water/structures, foliage,
//! boulders, and architectural framing — into ONE merged [`Mesh`] (single GPU
//! draw call, strictly `< 35_000` triangles for Quest 1).

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Mat4, Quat, Vec2, Vec3};
use pk_math::{Mulberry32, Noise2D, fbm, smoothstep};
use vp_sim::area::{
    AreaId, BOW_ORIGIN, FIELD_HALF, FIELD_LOCAL, FIELD_Y, GUN_ORIGIN, MID_RIDGE_LOCAL,
    depot_terrain_y, ridge_terrain_y,
};

use crate::mesh::{Look, Mesh, Vertex};
use crate::render::Light;

/// Hard per-area Quest 1 triangle budget for procedural environment meshes.
pub const MAX_ENV_TRIANGLES: usize = 35_000;

/// Lighting, sky gradient, and exponential fog preset for each world area.
///
/// - [`AreaId::Hub`]: unchanged [`Light::default()`] daylight room look.
/// - [`AreaId::BeaconRidge`]: crisp alpine dusk with a low golden-amber sun,
///   deep indigo zenith, warm peach/rose horizon, fog `0.008`, and cool pine ground.
/// - [`AreaId::RelayDepot`]: moody industrial twilight with a teal-slate zenith,
///   sodium-amber horizon, fog `0.010`, and concrete twilight ground.
pub fn light_for_area(area: AreaId) -> Light {
    match area {
        AreaId::Hub => Light::default(),
        AreaId::BeaconRidge => Light {
            sun: Vec3::new(-0.56, 0.30, -0.77).normalize(),
            sun_color: Vec3::new(2.25, 1.35, 0.64),
            exposure: 0.68,
            zenith: Vec3::new(0.14, 0.20, 0.48),
            horizon: Vec3::new(0.86, 0.46, 0.36),
            fog: 0.008,
            ground: Vec3::new(0.13, 0.20, 0.16),
            wind: 0.0,
        },
        AreaId::RelayDepot => Light {
            sun: Vec3::new(0.62, 0.36, -0.70).normalize(),
            sun_color: Vec3::new(1.85, 1.25, 0.68),
            exposure: 0.70,
            zenith: Vec3::new(0.10, 0.20, 0.28),
            horizon: Vec3::new(0.76, 0.48, 0.24),
            fog: 0.010,
            ground: Vec3::new(0.14, 0.15, 0.17),
            wind: 0.0,
        },
    }
}

/// Builds Beacon Ridge's procedural alpine environment centered around
/// [`BOW_ORIGIN`] as a single merged [`Mesh`] (1 draw call).
pub fn bow_env_mesh() -> Mesh {
    let mut m = Mesh::default();

    // 1. Sculpted alpine valley heightfield (40 x 36 quads = 2,880 tris)
    //    with biome vertex colors and warm firelight glow pools.
    m.append(&bow_terrain_mesh());

    // 2. Shimmering alpine valley creek water strip between watchtower and mid-ridge.
    m.append(&bow_creek_mesh());

    // 3. Timber watchtower corner posts, lintels, knee braces, and warm hanging lanterns.
    m.append(&bow_watchtower_framing());

    // 4. Deterministic low-poly pine trees (~28) and angular alpine boulders (~22).
    m.append(&bow_foliage_and_boulders());

    // 5. Rounded alpine stream cobbles & river stones along the creek bed and banks.
    m.append(&bow_stream_cobbles());

    // 6. 120+ deterministic low-poly crossed-blade grass tufts & meadow sedge.
    m.append(&bow_grass_tufts());

    // 7. Split-rail timber fences framing the mid-ridge flanks and gorge edges.
    m.append(&bow_split_rail_fences());

    // 8. The landing field's windsock mast, tall enough to be seen over
    // the cliff's edge from the watchtower (its lamp is in
    // [`strip_lights_mesh`]).
    m.append(&windsock_mast());

    // 9. The village down in the valley past the landing field: dark
    // houses (their lit windows are [`lantern_mesh`], drawn apart).
    m.append(&village_houses());

    m
}

/// Builds Relay Depot's procedural industrial twilight environment centered
/// around [`GUN_ORIGIN`] as a single merged [`Mesh`] (1 draw call).
pub fn gun_env_mesh() -> Mesh {
    let mut m = Mesh::default();

    // 1. Sculpted twilight valley heightfield (36 x 34 quads = 2,448 tris)
    //    with basalt/earth palette and sodium-lamp glow pools.
    m.append(&gun_terrain_mesh());

    // 2. Industrial overhead canopy ribs & sodium work-light bars over the workshop end.
    m.append(&gun_canopy_ribs());

    // 3. Perimeter floodlight poles with glowing sodium-amber luminaires.
    m.append(&gun_floodlight_poles());

    // 4. Concrete perimeter jersey barriers framing the depot courtyard.
    m.append(&gun_perimeter_barriers());

    // 5. Distant relay communication towers/pylons & twilight basalt boulders.
    m.append(&gun_towers_and_boulders());

    // 6. Perimeter security walls & slatted industrial fences with East rail & North service gates.
    m.append(&gun_perimeter_security_fences());

    // 7. Steel rail track spur and parked weathered industrial boxcar along the East bay.
    m.append(&gun_rail_spur_and_boxcar());

    // 8. Loaded industrial shelving racks along the West/NW bay and NE corner.
    m.append(&gun_shelving_racks());

    // 9. Heavy overhead & perimeter utility pipe runs with collars and sagging overhead power cables.
    m.append(&gun_pipes_and_cables());

    // 10. Lit Relay Power Control Booth framing the West workshop bay behind Breaker & Valve.
    m.append(&gun_control_booth());

    // 11. Scattered grounded industrial yard debris (pallets, cable spools, drums, concrete blocks).
    m.append(&gun_yard_debris());

    m
}

// ---------------------------------------------------------------------------
// Color & math helpers
// ---------------------------------------------------------------------------

#[inline]
fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

#[inline]
fn rgb_to_u8(c: [f32; 3]) -> [u8; 3] {
    [
        c[0].clamp(0.0, 255.0).round() as u8,
        c[1].clamp(0.0, 255.0).round() as u8,
        c[2].clamp(0.0, 255.0).round() as u8,
    ]
}

#[inline]
fn rand_range(rng: &mut Mulberry32, lo: f32, hi: f32) -> f32 {
    lo + (hi - lo) * (rng.next_f64() as f32)
}

/// Applies additive/blended warm light glow pools into a base sRGB color.
fn apply_light_pools(base: [f32; 3], pos: Vec3, lights: &[(Vec3, f32, [f32; 3], f32)]) -> [f32; 3] {
    let mut out = base;
    for &(center, radius, tint, strength) in lights {
        let d = (pos - center).length();
        if d < radius {
            let u = 1.0 - d / radius;
            let w = (u * u * strength).clamp(0.0, 0.85);
            out = lerp_rgb(out, tint, w);
        }
    }
    out
}

/// Builds a closed cone around `+Y` from `y0` (`radius`) to apex at `y1`,
/// outward-facing CCW triangles.
fn cone(radius: f32, y0: f32, y1: f32, segments: u32) -> Mesh {
    let mut m = Mesh::default();
    let dy = y1 - y0;
    let around = |k: u32| {
        let a = k as f32 / segments as f32 * TAU;
        Vec3::new(a.cos(), 0.0, -a.sin())
    };
    let apex = Vec3::Y * y1;
    for k in 0..segments {
        let (a, b) = (around(k), around(k + 1));
        let p0 = a * radius + Vec3::Y * y0;
        let p1 = b * radius + Vec3::Y * y0;
        let n = (p1 - p0)
            .cross(apex - p0)
            .normalize_or((a * dy + Vec3::Y * radius).normalize_or(Vec3::Y));
        let base = m.vertices.len() as u32;
        for p in [p0, p1, apex] {
            m.vertices.push(Vertex {
                pos: p.to_array(),
                normal: n.to_array(),
                color: [255, 255, 255, Look::Plain as u8],
            });
        }
        m.indices.extend([base, base + 1, base + 2]);
    }
    m.append(&Mesh::disc(radius, y0, true, segments));
    m
}

/// Builds a faceted low-poly angular boulder centered at the origin with radii
/// `(rx, ry, rz)` and deterministic organic perturbation from `seed`.
fn angular_boulder(rx: f32, ry: f32, rz: f32, seed: u32, color: [u8; 3]) -> Mesh {
    let rings: u32 = 4;
    let segments: u32 = 6;
    let mut rng = Mulberry32::new(seed);
    let freq_x = rand_range(&mut rng, 1.7, 2.8);
    let freq_y = rand_range(&mut rng, 1.9, 3.1);
    let freq_z = rand_range(&mut rng, 1.6, 2.7);
    let phase = rand_range(&mut rng, 0.0, TAU);

    let sample_dir = |r: u32, s: u32| -> Vec3 {
        let theta = r as f32 / rings as f32 * PI;
        let phi = (s % segments) as f32 / segments as f32 * TAU;
        let dir = Vec3::new(
            theta.sin() * phi.cos(),
            theta.cos(),
            -theta.sin() * phi.sin(),
        );
        let lump = 1.0
            + 0.18 * (dir.x * freq_x + phase).sin() * (dir.z * freq_z + phase * 0.7).cos()
            + 0.12 * (dir.y * freq_y - phase * 0.5).sin();
        // Flatten underside slightly so boulders sit solidly in terrain.
        let y_scale = if dir.y < 0.0 { 0.72 } else { 1.0 };
        Vec3::new(
            dir.x * rx * lump,
            dir.y * ry * lump * y_scale,
            dir.z * rz * lump,
        )
    };

    let mut m = Mesh::default();
    let c4 = [color[0], color[1], color[2], Look::Plain as u8];
    let mut push_tri = |a: Vec3, b: Vec3, c: Vec3| {
        let face = (b - a).cross(c - a);
        if face.length_squared() < 1e-8 {
            return;
        }
        let n = face.normalize();
        let base = m.vertices.len() as u32;
        for p in [a, b, c] {
            m.vertices.push(Vertex {
                pos: p.to_array(),
                normal: n.to_array(),
                color: c4,
            });
        }
        m.indices.extend([base, base + 1, base + 2]);
    };

    for r in 0..rings {
        for s in 0..segments {
            let p00 = sample_dir(r, s);
            let p10 = sample_dir(r + 1, s);
            let p11 = sample_dir(r + 1, s + 1);
            let p01 = sample_dir(r, s + 1);
            // Match Mesh::sphere outward CCW winding: [a, b, b+1] and [a, b+1, a+1].
            if r > 0 {
                push_tri(p00, p11, p01);
            }
            if r + 1 < rings {
                push_tri(p00, p10, p11);
            }
        }
    }
    m
}

/// Builds a low-poly alpine pine tree (trunk + 2 stacked cone tiers), grounded
/// at `y = 0.0`.
fn pine_tree(height: f32, radius: f32, snow_cap: bool, rng: &mut Mulberry32) -> Mesh {
    let mut m = Mesh::default();
    let trunk_h = height * 0.28;
    let trunk_r = (radius * 0.14).clamp(0.11, 0.24);
    let bark = [86, 58, 42];
    m.append(
        &Mesh::cylinder(trunk_r, trunk_h + 0.35, 6)
            .transformed(Mat4::from_translation(Vec3::Y * (0.5 * trunk_h - 0.15)))
            .painted(bark, Look::Wood),
    );

    let g_shift = rand_range(rng, -10.0, 12.0);
    let lower_col = rgb_to_u8([36.0 + g_shift * 0.4, 72.0 + g_shift, 50.0 + g_shift * 0.5]);
    let upper_col = if snow_cap {
        rgb_to_u8([176.0, 192.0, 206.0])
    } else {
        rgb_to_u8([46.0 + g_shift * 0.4, 88.0 + g_shift, 60.0 + g_shift * 0.5])
    };

    // Tier 1: broad lower boughs.
    let t1_y0 = height * 0.22;
    let t1_y1 = height * 0.72;
    m.append(&cone(radius, t1_y0, t1_y1, 7).painted(lower_col, Look::Plain));

    // Tier 2: narrower upper spire.
    let t2_y0 = height * 0.52;
    let t2_y1 = height;
    m.append(
        &cone(radius * 0.72, t2_y0, t2_y1, 7)
            .transformed(Mat4::from_rotation_y(0.45))
            .painted(upper_col, Look::Plain),
    );

    m
}

struct HeightfieldGrid {
    nx: usize,
    nz: usize,
    x_min: f32,
    x_max: f32,
    z_min: f32,
    z_max: f32,
}

/// Builds a regular heightfield mesh over `grid`, with finite-difference
/// vertex normals and per-vertex colors.
fn build_heightfield(
    grid: HeightfieldGrid,
    height_fn: impl Fn(f32, f32) -> f32,
    color_fn: impl Fn(Vec3, Vec3) -> [u8; 4],
) -> Mesh {
    let HeightfieldGrid {
        nx,
        nz,
        x_min,
        x_max,
        z_min,
        z_max,
    } = grid;
    let cols = nx + 1;
    let rows = nz + 1;
    let dx = (x_max - x_min) / nx as f32;
    let dz = (z_max - z_min) / nz as f32;

    let mut heights = vec![0.0f32; cols * rows];
    for iz in 0..rows {
        let wz = z_min + dz * iz as f32;
        for ix in 0..cols {
            let wx = x_min + dx * ix as f32;
            heights[iz * cols + ix] = height_fn(wx, wz);
        }
    }

    // Build vertex positions and CCW outward (+Y) triangle indices first,
    // then compute smooth finite-difference vertex normals by averaging the
    // unit finite-difference normals of all incident heightfield triangles
    // (avoids normal inversions across razor-sharp ridged-noise peaks).
    let mut positions = Vec::with_capacity(cols * rows);
    for iz in 0..rows {
        let wz = z_min + dz * iz as f32;
        for ix in 0..cols {
            let wx = x_min + dx * ix as f32;
            positions.push(Vec3::new(wx, heights[iz * cols + ix], wz));
        }
    }

    let mut indices = Vec::with_capacity(nx * nz * 6);
    let mut normals = vec![Vec3::ZERO; cols * rows];
    for iz in 0..nz {
        for ix in 0..nx {
            let i00 = (iz * cols + ix) as u32;
            let i10 = i00 + 1;
            let i01 = ((iz + 1) * cols + ix) as u32;
            let i11 = i01 + 1;
            // CCW outward (+Y) winding.
            for tri in [[i00, i01, i10], [i10, i01, i11]] {
                let p0 = positions[tri[0] as usize];
                let p1 = positions[tri[1] as usize];
                let p2 = positions[tri[2] as usize];
                let fn_unit = (p1 - p0).cross(p2 - p0).normalize_or(Vec3::Y);
                for v in tri {
                    normals[v as usize] += fn_unit;
                }
                indices.extend(tri);
            }
        }
    }

    let mut vertices = Vec::with_capacity(cols * rows);
    for (pos, n_acc) in positions.into_iter().zip(normals) {
        let normal = n_acc.normalize_or(Vec3::Y);
        let color = color_fn(pos, normal);
        vertices.push(Vertex {
            pos: pos.to_array(),
            normal: normal.to_array(),
            color,
        });
    }

    Mesh { vertices, indices }
}

// ---------------------------------------------------------------------------
// Beacon Ridge (bow_env_mesh)
// ---------------------------------------------------------------------------

/// Adjusted terrain height for rendering Beacon Ridge without z-fighting
/// against walkable `Surface::Floor` decks (watchtower, mid-ridge, landing field).
fn bow_render_terrain_y(wx: f32, wz: f32) -> f32 {
    let lx = wx - BOW_ORIGIN.x;
    let lz = wz - BOW_ORIGIN.z;
    let mut y = ridge_terrain_y(wx, wz);

    // Sink flat watchtower & mid-ridge pads by 0.025 m so Floor pieces never z-fight.
    let on_watchtower = lx.abs() <= 5.8 && (-6.0..=5.2).contains(&lz);
    let on_mid_ridge = lx.abs() <= 6.8 && (-21.5..=-8.2).contains(&lz);
    if on_watchtower || on_mid_ridge || y.abs() < 0.012 {
        y -= 0.025;
    }

    // Sink the landing field's flat pad under its Floor deck likewise.
    let on_field = (lx - FIELD_LOCAL.x).abs() <= FIELD_HALF.x + 0.6
        && (lz - FIELD_LOCAL.y).abs() <= FIELD_HALF.y + 0.6;
    if on_field && (y - FIELD_Y).abs() < 0.05 {
        y = FIELD_Y - 0.025;
    }

    y
}

fn bow_terrain_mesh() -> Mesh {
    let detail_noise = Noise2D::new(0xB3AC_7711);

    // Warm orange firelight glow pools around the watchtower brazier and 3 beacons.
    let firelights: [(Vec3, f32, [f32; 3], f32); 4] = [
        (
            vp_sim::bow_area::BRAZIER_FIRE_POS - Vec3::Y * 0.4,
            6.5,
            [255.0, 148.0, 56.0],
            0.62,
        ),
        (
            BOW_ORIGIN + Vec3::new(-3.2, 0.55, -4.4),
            6.5,
            [255.0, 140.0, 52.0],
            0.65,
        ),
        (
            BOW_ORIGIN + Vec3::new(0.0, 0.55, -19.2),
            7.2,
            [255.0, 142.0, 52.0],
            0.65,
        ),
        (
            BOW_ORIGIN + Vec3::new(0.0, FIELD_Y + 0.55, -39.5),
            8.0,
            [255.0, 146.0, 58.0],
            0.55,
        ),
    ];

    build_heightfield(
        HeightfieldGrid {
            nx: 40,
            nz: 61,
            x_min: BOW_ORIGIN.x - 44.0,
            x_max: BOW_ORIGIN.x + 44.0,
            z_min: BOW_ORIGIN.z - 100.0,
            z_max: BOW_ORIGIN.z + 22.0,
        },
        bow_render_terrain_y,
        |pos, normal| {
            let n = detail_noise.noise(pos.x as f64 * 0.09, pos.z as f64 * 0.09) as f32;
            let y = pos.y;
            let slope = 1.0 - normal.y.clamp(0.0, 1.0);

            // Base alpine biome palette.
            let creek_bed = [54.0, 72.0, 76.0];
            let meadow = [76.0 + n * 12.0, 108.0 + n * 14.0, 62.0 + n * 8.0];
            let granite = [108.0 + n * 10.0, 114.0 + n * 10.0, 124.0 + n * 10.0];
            let snow = [218.0 + n * 8.0, 224.0 + n * 8.0, 236.0 + n * 6.0];

            let mut col = meadow;

            // Creek bed transition below y = -0.15 (the upper level only:
            // the gorge, field and valley below are rock and meadow).
            if y < -0.10 && y > -3.0 {
                let t = smoothstep(-0.10, -0.75, y as f64) as f32;
                col = lerp_rgb(col, creek_bed, t);
            }

            // Alpine granite on rocky slopes and mid-high elevation.
            let rock_t = (smoothstep(0.14, 0.36, slope as f64)
                .max(smoothstep(2.4, 7.2, y as f64) * 0.85)) as f32;
            col = lerp_rgb(col, granite, rock_t);

            // Snow-capped upper ridges where slope holds snow.
            let snow_elev = smoothstep(7.0, 12.5, y as f64) as f32;
            let snow_slope = smoothstep(0.42, 0.72, normal.y as f64) as f32;
            col = lerp_rgb(col, snow, snow_elev * snow_slope);

            // Warm firelight vertex-color tint near watchtower brazier & 3 beacons.
            col = apply_light_pools(col, pos, &firelights);

            let rgb = rgb_to_u8(col);
            [rgb[0], rgb[1], rgb[2], Look::Plain as u8]
        },
    )
}

/// Shimmering alpine valley creek water strip (`y = -0.60`) winding between
/// the watchtower and mid-ridge clearing.
fn bow_creek_mesh() -> Mesh {
    let creek_noise = Noise2D::new(0xA1B2_C3D4);
    let nx = 28usize;
    let nz = 2usize;
    let x_min = -22.0f32;
    let x_max = 22.0f32;
    let half_w = 2.65f32;
    let water_y = -0.60f32;

    let cols = nx + 1;
    let rows = nz + 1;
    let mut m = Mesh {
        vertices: Vec::with_capacity(cols * rows),
        indices: Vec::with_capacity(nx * nz * 6),
    };

    for iz in 0..rows {
        let v_frac = iz as f32 / nz as f32; // 0..1 across width
        let z_off = (v_frac * 2.0 - 1.0) * half_w;
        let edge = (v_frac * 2.0 - 1.0).abs();
        let col = lerp_rgb([44.0, 118.0, 146.0], [74.0, 152.0, 174.0], edge * 0.7);
        let rgb = rgb_to_u8(col);
        for ix in 0..cols {
            let lx = x_min + (x_max - x_min) * (ix as f32 / nx as f32);
            let center_z = -9.0 + 1.4 * fbm(&creek_noise, lx as f64 * 0.08, 0.25, 2) as f32;
            let wx = BOW_ORIGIN.x + lx;
            let wz = BOW_ORIGIN.z + center_z + z_off;
            // Subtle normal ripple for shimmering specular highlights under Look::Metal.
            let rip = (lx * 0.7 + z_off * 1.1).sin() * 0.04;
            let n = Vec3::new(rip, 1.0, rip * 0.7).normalize();
            m.vertices.push(Vertex {
                pos: [wx, water_y, wz],
                normal: n.to_array(),
                color: [rgb[0], rgb[1], rgb[2], Look::Metal as u8],
            });
        }
    }

    for iz in 0..nz {
        for ix in 0..nx {
            let i00 = (iz * cols + ix) as u32;
            let i10 = i00 + 1;
            let i01 = ((iz + 1) * cols + ix) as u32;
            let i11 = i01 + 1;
            m.indices.extend([i00, i01, i10, i10, i01, i11]);
        }
    }
    m
}

/// Timber watchtower corner posts, lintels, knee braces, and warm hanging
/// lanterns framing the watchtower start deck around [`BOW_ORIGIN`].
fn bow_watchtower_framing() -> Mesh {
    let mut m = Mesh::default();
    let timber = [104, 70, 46];
    let dark_timber = [76, 50, 34];
    let iron = [56, 60, 68];
    let lantern_glow = [255, 184, 78];

    let post_h = 3.6;
    let post_r = 0.14;
    let corners = [
        Vec3::new(-4.75, 0.0, -5.20),
        Vec3::new(4.75, 0.0, -5.20),
        Vec3::new(-4.75, 0.0, 4.20),
        Vec3::new(4.75, 0.0, 4.20),
    ];

    for c in corners {
        let world = BOW_ORIGIN + c;
        // Main vertical timber corner post.
        m.append(
            &Mesh::cuboid(Vec3::new(post_r, 0.5 * post_h, post_r))
                .transformed(Mat4::from_translation(world + Vec3::Y * (0.5 * post_h)))
                .painted(timber, Look::Wood),
        );
        // Stone/iron footing collar.
        m.append(
            &Mesh::cuboid(Vec3::new(0.20, 0.12, 0.20))
                .transformed(Mat4::from_translation(world + Vec3::Y * 0.12))
                .painted(iron, Look::Metal),
        );
        // Corner post cap timber.
        m.append(
            &Mesh::cuboid(Vec3::new(0.18, 0.08, 0.18))
                .transformed(Mat4::from_translation(world + Vec3::Y * (post_h + 0.08)))
                .painted(dark_timber, Look::Wood),
        );
    }

    // Perimeter top timber lintels (left, right, back, and high open front portal beam).
    // Left and right longitudinal lintels (z from -5.2 to 4.2 -> half_z = 4.9).
    for sx in [-4.75f32, 4.75] {
        m.append(
            &Mesh::cuboid(Vec3::new(0.12, 0.14, 4.95))
                .transformed(Mat4::from_translation(
                    BOW_ORIGIN + Vec3::new(sx, post_h - 0.10, -0.50),
                ))
                .painted(dark_timber, Look::Wood),
        );
        // Low side safety rail along the deck perimeter.
        m.append(
            &Mesh::cuboid(Vec3::new(0.06, 0.06, 4.65))
                .transformed(Mat4::from_translation(
                    BOW_ORIGIN + Vec3::new(sx, 0.96, -0.50),
                ))
                .painted(timber, Look::Wood),
        );
    }
    // Back cross lintel and high front lookout header beam (clear above eye height).
    for sz in [-5.20f32, 4.20] {
        m.append(
            &Mesh::cuboid(Vec3::new(4.95, 0.14, 0.12))
                .transformed(Mat4::from_translation(
                    BOW_ORIGIN + Vec3::new(0.0, post_h - 0.10, sz),
                ))
                .painted(dark_timber, Look::Wood),
        );
    }
    // Back railing beam.
    m.append(
        &Mesh::cuboid(Vec3::new(4.65, 0.06, 0.06))
            .transformed(Mat4::from_translation(
                BOW_ORIGIN + Vec3::new(0.0, 0.96, 4.20),
            ))
            .painted(timber, Look::Wood),
    );

    // Angled knee braces under the front and back lintels.
    for sx in [-1.0f32, 1.0] {
        for sz in [-5.20f32, 4.20] {
            let x = sx * 4.25;
            m.append(
                &Mesh::cuboid(Vec3::new(0.55, 0.07, 0.07))
                    .transformed(Mat4::from_rotation_translation(
                        Quat::from_rotation_z(sx * 0.72),
                        BOW_ORIGIN + Vec3::new(x, post_h - 0.50, sz),
                    ))
                    .painted(timber, Look::Wood),
            );
        }
    }

    // Two warm hanging watchtower lanterns on the front posts.
    for sx in [-1.0f32, 1.0] {
        let x = sx * 4.42;
        let z = -5.05;
        m.append(
            &Mesh::cuboid(Vec3::new(0.18, 0.03, 0.03))
                .transformed(Mat4::from_translation(
                    BOW_ORIGIN + Vec3::new(sx * 4.55, 2.75, z),
                ))
                .painted(iron, Look::Metal),
        );
        m.append(
            &Mesh::cuboid(Vec3::new(0.09, 0.13, 0.09))
                .transformed(Mat4::from_translation(BOW_ORIGIN + Vec3::new(x, 2.54, z)))
                .painted(lantern_glow, Look::Glow),
        );
        m.append(
            &Mesh::cuboid(Vec3::new(0.11, 0.03, 0.11))
                .transformed(Mat4::from_translation(BOW_ORIGIN + Vec3::new(x, 2.68, z)))
                .painted(iron, Look::Metal),
        );
    }

    m
}

fn bow_pad_clearance(lx: f32, lz: f32) -> bool {
    // Keep clear of watchtower deck, drawbridge/creek crossing lane, mid-ridge
    // clearing, zipline flight corridor, and the landing field.
    let near_watchtower = lx.abs() < 6.8 && (-6.6..=6.0).contains(&lz);
    let near_mid_ridge = (lx - MID_RIDGE_LOCAL.x).abs() < 8.0 && (-22.5..=-7.5).contains(&lz);
    let near_field = lx.abs() < 9.0 && (-50.0..=-20.0).contains(&lz);
    let central_sightline = lx.abs() < 4.5 && (-50.0..=2.0).contains(&lz);
    near_watchtower || near_mid_ridge || near_field || central_sightline
}

/// Places ~28 deterministic low-poly pine trees and ~22 angular alpine boulders
/// outside the walkable pads around Beacon Ridge.
fn bow_foliage_and_boulders() -> Mesh {
    let mut m = Mesh::default();
    let mut rng = Mulberry32::new(0xB3AC_2026);

    // 28 low-poly alpine pine trees distributed around the valley flanks & ridges.
    let mut placed_trees = Vec::with_capacity(40);
    let mut attempts = 0;
    while placed_trees.len() < 40 && attempts < 800 {
        attempts += 1;
        let lx = rand_range(&mut rng, -36.0, 36.0);
        let lz = rand_range(&mut rng, -85.0, 16.0);
        if bow_pad_clearance(lx, lz) {
            continue;
        }
        let wx = BOW_ORIGIN.x + lx;
        let wz = BOW_ORIGIN.z + lz;
        let y = ridge_terrain_y(wx, wz);
        // Avoid deep creek channel and extreme high snow peaks.
        if !(-0.15..=11.5).contains(&y) {
            continue;
        }
        let pos2 = Vec2::new(lx, lz);
        if placed_trees.iter().any(|&p: &Vec2| p.distance(pos2) < 4.2) {
            continue;
        }
        placed_trees.push(pos2);

        let height = rand_range(&mut rng, 4.2, 7.6);
        let radius = height * rand_range(&mut rng, 0.24, 0.32);
        let yaw = rand_range(&mut rng, 0.0, TAU);
        let snow_cap = y > 5.8;
        let tree = pine_tree(height, radius, snow_cap, &mut rng).transformed(
            Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), Vec3::new(wx, y, wz)),
        );
        m.append(&tree);
    }

    // 22 angular alpine granite boulders framing the creek banks and slopes.
    let mut placed_rocks = Vec::with_capacity(22);
    attempts = 0;
    while placed_rocks.len() < 22 && attempts < 800 {
        attempts += 1;
        let lx = rand_range(&mut rng, -34.0, 34.0);
        let lz = rand_range(&mut rng, -85.0, 14.0);
        if bow_pad_clearance(lx, lz) {
            continue;
        }
        let wx = BOW_ORIGIN.x + lx;
        let wz = BOW_ORIGIN.z + lz;
        let y = ridge_terrain_y(wx, wz);
        if y < -0.55 {
            continue;
        }
        let pos2 = Vec2::new(lx, lz);
        if placed_rocks.iter().any(|&p: &Vec2| p.distance(pos2) < 3.4) {
            continue;
        }
        placed_rocks.push(pos2);

        let rx = rand_range(&mut rng, 0.75, 2.2);
        let ry = rand_range(&mut rng, 0.55, 1.55);
        let rz = rand_range(&mut rng, 0.75, 2.1);
        let yaw = rand_range(&mut rng, 0.0, TAU);
        let tone = rand_range(&mut rng, 96.0, 134.0);
        let col = rgb_to_u8([tone, tone + 4.0, tone + 12.0]);
        let rock_seed = 0x5100_u32.wrapping_add(placed_rocks.len() as u32 * 97);
        let rock = angular_boulder(rx, ry, rz, rock_seed, col).transformed(
            Mat4::from_rotation_translation(
                Quat::from_rotation_y(yaw),
                Vec3::new(wx, y + ry * 0.30, wz),
            ),
        );
        m.append(&rock);
    }

    m
}

/// Builds a smooth flattened river cobble centered at the origin with radii
/// `(rx, ry, rz)` and subtle organic perturbation from `seed`.
fn river_cobble(rx: f32, ry: f32, rz: f32, seed: u32, color: [u8; 3]) -> Mesh {
    let rings: u32 = 3;
    let segments: u32 = 6;
    let mut rng = Mulberry32::new(seed);
    let phase = rand_range(&mut rng, 0.0, TAU);

    let sample = |r: u32, s: u32| -> Vec3 {
        let theta = r as f32 / rings as f32 * PI;
        let phi = (s % segments) as f32 / segments as f32 * TAU;
        let dir = Vec3::new(
            theta.sin() * phi.cos(),
            theta.cos(),
            -theta.sin() * phi.sin(),
        );
        let lump = 1.0 + 0.10 * (dir.x * 2.1 + phase).sin() * (dir.z * 2.3 - phase).cos();
        let y_scale = if dir.y < 0.0 { 0.55 } else { 1.0 };
        Vec3::new(
            dir.x * rx * lump,
            dir.y * ry * lump * y_scale,
            dir.z * rz * lump,
        )
    };

    let mut m = Mesh::default();
    let c4 = [color[0], color[1], color[2], Look::Plain as u8];
    let mut push_tri = |a: Vec3, b: Vec3, c: Vec3| {
        let face = (b - a).cross(c - a);
        if face.length_squared() < 1e-8 {
            return;
        }
        let n = face.normalize();
        let base = m.vertices.len() as u32;
        for p in [a, b, c] {
            m.vertices.push(Vertex {
                pos: p.to_array(),
                normal: n.to_array(),
                color: c4,
            });
        }
        m.indices.extend([base, base + 1, base + 2]);
    };

    for r in 0..rings {
        for s in 0..segments {
            let p00 = sample(r, s);
            let p10 = sample(r + 1, s);
            let p11 = sample(r + 1, s + 1);
            let p01 = sample(r, s + 1);
            if r > 0 {
                push_tri(p00, p11, p01);
            }
            if r + 1 < rings {
                push_tri(p00, p10, p11);
            }
        }
    }
    m
}

/// Deterministic alpine creek center Z (local to [`BOW_ORIGIN`]) matching `bow_creek_mesh`.
fn bow_creek_center_z(creek_noise: &Noise2D, lx: f32) -> f32 {
    -9.0 + 1.4 * fbm(creek_noise, lx as f64 * 0.08, 0.25, 2) as f32
}

/// Rounded alpine stream cobbles & river stones placed along the creek bed and
/// wet banks (`z ≈ -9.8..-8.0`), keeping the central drawbridge crossing
/// (`|lx| < 2.2`) completely clear.
fn bow_stream_cobbles() -> Mesh {
    let mut m = Mesh::default();
    let creek_noise = Noise2D::new(0xA1B2_C3D4);
    let mut rng = Mulberry32::new(0xC0BB_1E55);

    let mut placed: Vec<Vec2> = Vec::with_capacity(68);
    let mut attempts = 0;
    while placed.len() < 68 && attempts < 1400 {
        attempts += 1;
        let side = if rng.next_f64() < 0.5 { -1.0f32 } else { 1.0 };
        let lx = side * rand_range(&mut rng, 2.35, 19.5);
        let center_z = bow_creek_center_z(&creek_noise, lx);
        // Concentrate along both banks and partially submerged stream bed.
        let z_off = rand_range(&mut rng, -2.55, 2.55);
        let lz = center_z + z_off;
        // Never intrude on watchtower deck or mid-ridge deck.
        if lx.abs() < 5.4 && (-5.8..=4.8).contains(&lz) {
            continue;
        }
        if lx.abs() < 6.3 && (-21.0..=-8.6).contains(&lz) {
            continue;
        }
        let pos2 = Vec2::new(lx, lz);
        if placed.iter().any(|&p| p.distance(pos2) < 0.65) {
            continue;
        }
        placed.push(pos2);

        let wx = BOW_ORIGIN.x + lx;
        let wz = BOW_ORIGIN.z + lz;
        let ground_y = bow_render_terrain_y(wx, wz);
        let rx = rand_range(&mut rng, 0.18, 0.56);
        let ry = rand_range(&mut rng, 0.11, 0.28);
        let rz = rand_range(&mut rng, 0.16, 0.48);
        let yaw = rand_range(&mut rng, 0.0, TAU);

        // Wet darker river slate in the creek channel, paler mossy granite on the banks.
        let wet = smoothstep(-0.20, -0.65, ground_y as f64) as f32;
        let tone = rand_range(&mut rng, 88.0, 128.0) * (1.0 - 0.30 * wet);
        let moss = rand_range(&mut rng, 0.0, 14.0) * (1.0 - wet);
        let col = rgb_to_u8([tone, tone + 5.0 + moss, tone + 12.0]);

        let seed = 0x9100_u32.wrapping_add(placed.len() as u32 * 53);
        let seat_y = ground_y.max(-0.72) + ry * 0.28;
        let cobble = river_cobble(rx, ry, rz, seed, col).transformed(
            Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), Vec3::new(wx, seat_y, wz)),
        );
        m.append(&cobble);
    }

    m
}

/// Returns true if `(lx, lz)` overlaps any Beacon Ridge walkable deck,
/// drawbridge crossing lane, or distant supply shelf footing.
fn bow_walkable_pad_overlap(lx: f32, lz: f32) -> bool {
    let on_watchtower = lx.abs() < 5.35 && (-5.85..=4.85).contains(&lz);
    let on_mid_ridge = lx.abs() < 6.35 && (-21.15..=-8.45).contains(&lz);
    let on_field = (lx - FIELD_LOCAL.x).abs() < FIELD_HALF.x + 0.4
        && (lz - FIELD_LOCAL.y).abs() < FIELD_HALF.y + 0.4;
    let on_drawbridge = lx.abs() < 2.35 && (-9.2..=-5.2).contains(&lz);
    let on_ledge = (lx - 5.0).abs() < 0.85 && (lz + 18.0).abs() < 0.95;
    on_watchtower || on_mid_ridge || on_field || on_drawbridge || on_ledge
}

/// Appends one deterministic 3-blade crossed grass/sedge tuft grounded at `base`,
/// with two-sided outward normals so backface culling never hides blades.
fn append_grass_tuft(m: &mut Mesh, base: Vec3, height: f32, radius: f32, yaw: f32, col: [u8; 3]) {
    let tip_col = rgb_to_u8([
        col[0] as f32 + 28.0,
        col[1] as f32 + 30.0,
        col[2] as f32 + 12.0,
    ]);
    let base_c4 = [col[0], col[1], col[2], Look::Plain as u8];
    let tip_c4 = [tip_col[0], tip_col[1], tip_col[2], Look::Plain as u8];

    for b in 0..3 {
        let a = yaw + b as f32 * (TAU / 3.0);
        let dir = Vec3::new(a.cos(), 0.0, -a.sin());
        let side = Vec3::new(-dir.z, 0.0, dir.x);
        let bw = radius * 0.42;
        let bh = height * (0.88 + 0.12 * (b as f32));
        let lean = dir * (radius * 0.55);

        let p0 = base - side * bw - Vec3::Y * 0.03;
        let p1 = base + side * bw - Vec3::Y * 0.03;
        let p2 = base + lean + Vec3::Y * bh;

        let face = (p1 - p0).cross(p2 - p0);
        if face.length_squared() < 1e-8 {
            continue;
        }
        let n = face.normalize();
        // Front side (CCW).
        let i0 = m.vertices.len() as u32;
        m.vertices.push(Vertex {
            pos: p0.to_array(),
            normal: n.to_array(),
            color: base_c4,
        });
        m.vertices.push(Vertex {
            pos: p1.to_array(),
            normal: n.to_array(),
            color: base_c4,
        });
        m.vertices.push(Vertex {
            pos: p2.to_array(),
            normal: n.to_array(),
            color: tip_c4,
        });
        m.indices.extend([i0, i0 + 1, i0 + 2]);

        // Back side (flipped winding + negated normal).
        let nb = (-n).to_array();
        let i1 = m.vertices.len() as u32;
        m.vertices.push(Vertex {
            pos: p0.to_array(),
            normal: nb,
            color: base_c4,
        });
        m.vertices.push(Vertex {
            pos: p2.to_array(),
            normal: nb,
            color: tip_c4,
        });
        m.vertices.push(Vertex {
            pos: p1.to_array(),
            normal: nb,
            color: base_c4,
        });
        m.indices.extend([i1, i1 + 1, i1 + 2]);
    }
}

/// 160 deterministic low-poly crossed-blade grass tufts & meadow sedge clustered
/// along creek banks, watchtower flanks, mid-ridge meadow edges, and the landing field's edges.
fn bow_grass_tufts() -> Mesh {
    let mut m = Mesh::default();
    let mut rng = Mulberry32::new(0x6BA5_5EED);
    let creek_noise = Noise2D::new(0xA1B2_C3D4);

    let mut placed: Vec<Vec2> = Vec::with_capacity(160);
    // 4 themed ecological bands: creek banks, watchtower flanks, mid-ridge edges, field edges.
    let target_total = 160usize;
    let mut attempts = 0;
    while placed.len() < target_total && attempts < 4000 {
        attempts += 1;
        let zone = placed.len() % 4;
        let (lx, lz) = match zone {
            // Creek banks (both sides of valley stream).
            0 => {
                let side = if rng.next_f64() < 0.5 { -1.0f32 } else { 1.0 };
                let x = side * rand_range(&mut rng, 2.5, 19.0);
                let cz = bow_creek_center_z(&creek_noise, x);
                let bank_side = if rng.next_f64() < 0.5 { -1.0f32 } else { 1.0 };
                let z = cz + bank_side * rand_range(&mut rng, 1.85, 3.4);
                (x, z)
            }
            // Watchtower flanks & alpine meadow border.
            1 => {
                let side = if rng.next_f64() < 0.5 { -1.0f32 } else { 1.0 };
                (
                    side * rand_range(&mut rng, 5.5, 16.5),
                    rand_range(&mut rng, -6.5, 6.5),
                )
            }
            // Mid-ridge meadow edges.
            2 => {
                let side = if rng.next_f64() < 0.5 { -1.0f32 } else { 1.0 };
                (
                    side * rand_range(&mut rng, 6.5, 17.5),
                    rand_range(&mut rng, -22.5, -8.5),
                )
            }
            // The landing field's edges.
            _ => {
                let side = if rng.next_f64() < 0.5 { -1.0f32 } else { 1.0 };
                (
                    side * rand_range(&mut rng, 7.5, 10.0),
                    rand_range(&mut rng, -48.0, -34.0),
                )
            }
        };

        if bow_walkable_pad_overlap(lx, lz) {
            continue;
        }
        let wx = BOW_ORIGIN.x + lx;
        let wz = BOW_ORIGIN.z + lz;
        let y = bow_render_terrain_y(wx, wz);
        // Keep grass above stream water and below high barren rock/snow
        // peaks; on the field's edges, near the field.
        let band = if lz < -30.0 {
            FIELD_Y - 0.3..=FIELD_Y + 2.5
        } else {
            -0.42..=4.8
        };
        if !band.contains(&y) {
            continue;
        }
        let pos2 = Vec2::new(lx, lz);
        if placed.iter().any(|&p| p.distance(pos2) < 0.58) {
            continue;
        }
        placed.push(pos2);

        let height = rand_range(&mut rng, 0.24, 0.54);
        let radius = rand_range(&mut rng, 0.14, 0.26);
        let yaw = rand_range(&mut rng, 0.0, TAU);
        // Blend lush creek sedge green with warm alpine meadow golden-olive.
        let warm = rand_range(&mut rng, 0.0, 1.0);
        let col = rgb_to_u8(lerp_rgb([48.0, 96.0, 44.0], [92.0, 108.0, 50.0], warm));
        append_grass_tuft(&mut m, Vec3::new(wx, y, wz), height, radius, yaw, col);
    }

    m
}

/// Split-rail timber fences framing the mid-ridge clearing flanks and gorge edges,
/// keeping the drawbridge approach (`|lx| < 2.3`) and zipline flight corridor clear.
fn bow_split_rail_fences() -> Mesh {
    let mut m = Mesh::default();
    let post_col = [92, 66, 44];
    let rail_col = [116, 84, 54];

    let mut add_fence_run = |a_local: Vec3, b_local: Vec3, bays: usize| {
        let a = BOW_ORIGIN + a_local;
        let b = BOW_ORIGIN + b_local;
        let dir = b - a;
        let total_len = dir.length();
        if total_len < 0.2 || bays == 0 {
            return;
        }
        let yaw = dir.x.atan2(dir.z);
        let rot = Quat::from_rotation_y(yaw);
        let post_h = 0.94f32;

        // Vertical timber fence posts.
        for i in 0..=bays {
            let t = i as f32 / bays as f32;
            let p = a.lerp(b, t);
            let tilt_z = if i % 2 == 0 { 0.02 } else { -0.02 };
            m.append(
                &Mesh::cuboid(Vec3::new(0.055, 0.5 * post_h, 0.055))
                    .transformed(Mat4::from_rotation_translation(
                        rot * Quat::from_rotation_z(tilt_z),
                        p + Vec3::Y * (0.5 * post_h - 0.06),
                    ))
                    .painted(post_col, Look::Wood),
            );
        }

        // Two horizontal split rails per bay.
        let bay_len = total_len / bays as f32;
        for i in 0..bays {
            let t = (i as f32 + 0.5) / bays as f32;
            let mid = a.lerp(b, t);
            for (rail_y, slight_pitch) in [(0.40f32, 0.015f32), (0.74, -0.012)] {
                m.append(
                    &Mesh::cuboid(Vec3::new(0.036, 0.042, 0.5 * bay_len + 0.06))
                        .transformed(Mat4::from_rotation_translation(
                            rot * Quat::from_rotation_x(slight_pitch),
                            mid + Vec3::Y * rail_y,
                        ))
                        .painted(rail_col, Look::Wood),
                );
            }
        }
    };

    // Mid-ridge south gorge edge (west & east wings, clear of drawbridge landing).
    add_fence_run(
        Vec3::new(-5.85, 0.0, -8.85),
        Vec3::new(-2.45, 0.0, -8.85),
        2,
    );
    add_fence_run(Vec3::new(2.45, 0.0, -8.85), Vec3::new(5.85, 0.0, -8.85), 2);

    // Mid-ridge west & east meadow flanks (clear behind the east supply shelf at x = +5.0).
    add_fence_run(
        Vec3::new(-6.05, 0.0, -8.85),
        Vec3::new(-6.05, 0.0, -20.65),
        5,
    );
    add_fence_run(Vec3::new(6.05, 0.0, -8.85), Vec3::new(6.05, 0.0, -20.65), 5);

    // Mid-ridge north cliff edge (west & east wings, clear of zipline launch post at x = 0).
    add_fence_run(
        Vec3::new(-5.85, 0.0, -20.65),
        Vec3::new(-2.35, 0.0, -20.65),
        2,
    );
    add_fence_run(
        Vec3::new(2.35, 0.0, -20.65),
        Vec3::new(5.85, 0.0, -20.65),
        2,
    );

    // Watchtower front gorge-edge short wing rails (clear of drawbridge & Beacon 0).
    add_fence_run(
        Vec3::new(-4.55, 0.0, -5.35),
        Vec3::new(-2.35, 0.0, -5.35),
        1,
    );
    add_fence_run(Vec3::new(2.35, 0.0, -5.35), Vec3::new(4.55, 0.0, -5.35), 1);

    m
}

/// Where the village's houses stand, down in the valley past the landing
/// field (world positions of their floors), and which way each faces.
fn village_spots() -> Vec<(Vec3, f32)> {
    let mut rng = Mulberry32::new(0x7111_A9E5);
    let mut out: Vec<(Vec3, f32)> = Vec::with_capacity(14);
    let mut attempts = 0;
    while out.len() < 14 && attempts < 400 {
        attempts += 1;
        let lx = rand_range(&mut rng, -22.0, 22.0);
        let lz = rand_range(&mut rng, -84.0, -60.0);
        let at = Vec3::new(BOW_ORIGIN.x + lx, 0.0, BOW_ORIGIN.z + lz);
        if out
            .iter()
            .any(|(p, _)| Vec2::new(p.x - at.x, p.z - at.z).length() < 5.0)
        {
            continue;
        }
        let y = bow_render_terrain_y(at.x, at.z);
        if y > -10.0 {
            continue;
        }
        // Facing up the valley, toward the field, give or take.
        let yaw = PI + rand_range(&mut rng, -0.5, 0.5);
        out.push((Vec3::new(at.x, y, at.z), yaw));
    }
    out
}

/// Where the landing field's windsock mast stands (its foot).
pub const MAST_AT: Vec3 = Vec3::new(BOW_ORIGIN.x + 3.0, FIELD_Y, BOW_ORIGIN.z - 47.0);
/// How tall the mast is.
pub const MAST_HEIGHT: f32 = 10.0;

/// The landing field's mast: a tall pole with a striped windsock streaming
/// from its top.
fn windsock_mast() -> Mesh {
    let mut m = Mesh::default();
    m.append(
        &Mesh::cuboid(Vec3::new(0.08, 0.5 * MAST_HEIGHT, 0.08))
            .transformed(Mat4::from_translation(
                MAST_AT + Vec3::Y * 0.5 * MAST_HEIGHT,
            ))
            .painted([196, 198, 202], Look::Metal),
    );
    m.append(
        &Mesh::cuboid(Vec3::new(0.4, 0.1, 0.4))
            .transformed(Mat4::from_translation(MAST_AT + Vec3::Y * 0.1))
            .painted([120, 116, 110], Look::Plain),
    );
    // The sock: four bands, narrowing, alternately orange and white,
    // streaming off with the wind (toward +X).
    for k in 0..4 {
        let half = 0.32 - 0.05 * k as f32;
        let col = if k % 2 == 0 {
            [236, 108, 42]
        } else {
            [240, 240, 236]
        };
        m.append(
            &Mesh::cuboid(Vec3::new(0.3, half, half))
                .transformed(Mat4::from_translation(
                    MAST_AT
                        + Vec3::new(
                            0.35 + 0.6 * k as f32,
                            MAST_HEIGHT - 0.45 - 0.08 * k as f32,
                            0.0,
                        ),
                ))
                .painted(col, Look::Plain),
        );
    }
    m
}

/// The village's houses: dark timber walls under steep roofs.
fn village_houses() -> Mesh {
    let mut m = Mesh::default();
    for (k, (at, yaw)) in village_spots().into_iter().enumerate() {
        let w = 1.6 + 0.3 * (k % 3) as f32;
        let turn = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), at);
        m.append(
            &Mesh::cuboid(Vec3::new(w, 1.3, 1.5))
                .transformed(turn * Mat4::from_translation(Vec3::Y * 1.1))
                .painted([86, 64, 48], Look::Wood),
        );
        // The roof: a long box turned on its edge, half sunk in the walls.
        m.append(
            &Mesh::cuboid(Vec3::new(w + 0.25, 1.15, 1.15))
                .transformed(
                    turn * Mat4::from_translation(Vec3::Y * 2.4)
                        * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_4),
                )
                .painted([58, 46, 44], Look::Plain),
        );
    }
    m
}

/// The village's lit windows and street lanterns, as one glowing mesh:
/// drawn dark until the glider is down, then warm (`Sim::village_lights`).
pub fn lantern_mesh() -> Mesh {
    let mut m = Mesh::default();
    for (at, yaw) in village_spots() {
        let turn = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), at);
        for x in [-0.7f32, 0.7] {
            m.append(
                &Mesh::cuboid(Vec3::new(0.28, 0.32, 0.05))
                    .transformed(turn * Mat4::from_translation(Vec3::new(x, 1.2, -1.52)))
                    .painted([255, 255, 255], Look::Glow),
            );
        }
        // A lantern on a post by the door.
        m.append(
            &Mesh::cuboid(Vec3::new(0.22, 0.22, 0.22))
                .transformed(turn * Mat4::from_translation(Vec3::new(1.9, 1.8, -2.0)))
                .painted([255, 255, 255], Look::Glow),
        );
    }
    m
}

/// The landing strip's lamps along both edges of the strip, as one glowing
/// mesh: drawn dim until both landing beacons burn.
pub fn strip_lights_mesh() -> Mesh {
    use vp_sim::bow_area::{STRIP_END_Z, STRIP_HALF_WIDTH, STRIP_START_Z};
    let mut m = Mesh::default();
    let n = 7;
    for k in 0..n {
        let z = STRIP_START_Z + (STRIP_END_Z - STRIP_START_Z) * k as f32 / (n - 1) as f32;
        for side in [-1.0f32, 1.0] {
            let at = Vec3::new(
                BOW_ORIGIN.x + side * (STRIP_HALF_WIDTH + 0.25),
                FIELD_Y + 0.1,
                z,
            );
            m.append(
                &Mesh::cuboid(Vec3::new(0.08, 0.08, 0.08))
                    .transformed(Mat4::from_translation(at))
                    .painted([255, 255, 255], Look::Glow),
            );
        }
    }
    // The lamp on top of the windsock mast.
    m.append(
        &Mesh::cuboid(Vec3::new(0.16, 0.16, 0.16))
            .transformed(Mat4::from_translation(
                MAST_AT + Vec3::Y * (MAST_HEIGHT + 0.16),
            ))
            .painted([255, 255, 255], Look::Glow),
    );
    m
}

/// How far the snow reaches round the head (half its width), and its
/// repeat height: the mesh holds two copies stacked, so moved down by its
/// fall modulo [`SNOW_REPEAT`] it always fills the view.
pub const SNOW_HALF: f32 = 9.0;
pub const SNOW_REPEAT: f32 = 12.0;

/// Falling snow round the head: `flakes` small crossed flakes in a box
/// [`SNOW_HALF`] wide either side, repeated twice up (`seed` picks them).
pub fn snow_mesh(flakes: usize, seed: u32) -> Mesh {
    let mut rng = Mulberry32::new(seed);
    let mut m = Mesh::default();
    for _ in 0..flakes {
        let p = Vec3::new(
            rand_range(&mut rng, -SNOW_HALF, SNOW_HALF),
            rand_range(&mut rng, 0.0, SNOW_REPEAT),
            rand_range(&mut rng, -SNOW_HALF, SNOW_HALF),
        );
        let r = rand_range(&mut rng, 0.007, 0.014);
        let yaw = rand_range(&mut rng, 0.0, TAU);
        for copy in [0.0, -SNOW_REPEAT] {
            let at = p + Vec3::Y * copy;
            // Two crossed quads, slanted by the wind.
            for turn in [yaw, yaw + FRAC_PI_2] {
                let q = Quat::from_rotation_y(turn) * Quat::from_rotation_z(0.35);
                let base = m.vertices.len() as u32;
                for (u, v) in [(-1.0f32, -1.6f32), (1.0, -1.6), (1.0, 1.6), (-1.0, 1.6)] {
                    m.vertices.push(Vertex {
                        pos: (at + q * Vec3::new(u * r, v * r, 0.0)).to_array(),
                        normal: (q * Vec3::Z).to_array(),
                        color: [255, 255, 255, Look::Glow as u8],
                    });
                }
                // Both sides.
                m.indices
                    .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
                m.indices
                    .extend([base, base + 2, base + 1, base, base + 3, base + 2]);
            }
        }
    }
    m
}

/// The storm's front: a tall dark curtain across the pass with a ragged
/// top, centred on x = 0, at z = 0, facing +Z; drawn far down the pass and
/// moved toward the ridge as the storm comes (`Sim::storm`).
pub fn storm_wall_mesh() -> Mesh {
    let mut rng = Mulberry32::new(0x5703_3A11);
    let mut m = Mesh::default();
    let cols = 72;
    let half_w = 90.0;
    // Rounded billows along the top (each a half-ellipse of random width and
    // height), so the front reads as cloud, not another mountain range.
    let mut billows = Vec::new();
    let mut at = -half_w - 10.0;
    while at < half_w + 10.0 {
        let w = rand_range(&mut rng, 8.0, 20.0);
        billows.push((at + w * 0.5, w * 0.5, rand_range(&mut rng, 4.0, 14.0)));
        at += w * rand_range(&mut rng, 0.55, 0.8);
    }
    let base = m.vertices.len() as u32;
    for k in 0..=cols {
        let x = -half_w + 2.0 * half_w * k as f32 / cols as f32;
        let bulge = billows
            .iter()
            .map(|&(c, r, h)| {
                let u = (x - c) / r;
                if u.abs() < 1.0 {
                    h * (1.0 - u * u).sqrt()
                } else {
                    0.0
                }
            })
            .fold(0.0f32, f32::max);
        let top = 36.0 + bulge;
        let lean = -0.3 * bulge;
        for (y, z) in [(-30.0f32, 0.0f32), (top, lean)] {
            m.vertices.push(Vertex {
                pos: [x, y, z],
                normal: [0.0, 0.0, 1.0],
                color: [255, 255, 255, Look::Cloud as u8],
            });
        }
    }
    for k in 0..cols as u32 {
        let a = base + 2 * k;
        m.indices.extend([a, a + 2, a + 3, a, a + 3, a + 1]);
        m.indices.extend([a, a + 3, a + 2, a, a + 1, a + 3]);
    }
    m
}

/// Beacon Ridge's light as the storm comes on (`storm` 0..1): the sky
/// darkens to slate, the sun dims and the fog closes in.
pub fn storm_light(base: Light, storm: f32) -> Light {
    let t = storm.clamp(0.0, 1.0);
    // The sky goes over early (the storm's front shuts out the sunset);
    // the fog closes in late.
    let sky = smoothstep(0.05, 0.75, t as f64) as f32;
    let grey = Vec3::new(0.13, 0.14, 0.17);
    Light {
        sun: base.sun,
        sun_color: base.sun_color * (1.0 - 0.6 * sky),
        exposure: base.exposure,
        zenith: base.zenith.lerp(Vec3::new(0.07, 0.08, 0.10), sky),
        horizon: base.horizon.lerp(grey, sky),
        fog: base.fog + 0.012 * t * t,
        ground: base.ground.lerp(Vec3::new(0.07, 0.08, 0.09), sky),
        wind: base.wind.max(t),
    }
}

/// The light a frame of `sim` is drawn in: its area's, darkened by Beacon
/// Ridge's storm there.
pub fn light_for_sim(sim: &vp_sim::Sim) -> Light {
    let area = sim.area_of_head();
    let base = light_for_area(area);
    match area {
        AreaId::BeaconRidge => storm_light(base, sim.storm()),
        _ => base,
    }
}

/// Builds a single dynamic camera-facing billboard mesh for soft rising smoke
/// billows above every currently lit Beacon Ridge signal beacon (`<= 1` draw
/// call total; empty mesh when no beacon is lit).
///
/// Lit beacons are detected via `flames` lying within `1.2 m` horizontally of
/// [`vp_sim::bow_area::BEACON_POSITIONS`] (zero `vp_sim` changes needed).
pub fn beacon_smoke_mesh(flames: &[vp_sim::FlameView], eye_pos: Vec3, time: f32) -> Mesh {
    use vp_sim::bow_area::BEACON_POSITIONS;

    const PUFFS_PER_BEACON: usize = 5;
    const SIDES: usize = 12;

    let mut puffs: Vec<(f32, Vec3, f32, [u8; 3])> = Vec::new();
    for (b_idx, &beacon) in BEACON_POSITIONS.iter().enumerate() {
        let lit = flames
            .iter()
            .any(|f| Vec2::new(f.pos.x - beacon.x, f.pos.z - beacon.z).length() <= 1.2);
        if !lit {
            continue;
        }
        for k in 0..PUFFS_PER_BEACON {
            let phase = (time * 0.24 + k as f32 / PUFFS_PER_BEACON as f32 + b_idx as f32 * 0.17)
                .rem_euclid(1.0);
            let y_off = 0.72 + phase * 3.80;
            let drift_x = 0.45 * phase * phase
                + 0.14 * (time * 1.1 + k as f32 * 1.9 + b_idx as f32).sin() * phase;
            let drift_z =
                -0.34 * phase * phase + 0.10 * (time * 0.85 + k as f32 * 2.3).cos() * phase;
            let center = beacon + Vec3::new(drift_x, y_off, drift_z);
            let radius = 0.17 + 0.34 * phase;
            let tone = lerp_rgb([204.0, 202.0, 200.0], [234.0, 238.0, 244.0], phase);
            let dist_sq = (center - eye_pos).length_squared();
            puffs.push((dist_sq, center, radius, rgb_to_u8(tone)));
        }
    }

    if puffs.is_empty() {
        return Mesh::default();
    }

    // Sort back-to-front for clean translucent blending.
    puffs.sort_by(|a, b| b.0.total_cmp(&a.0));

    let mut m = Mesh {
        vertices: Vec::with_capacity(puffs.len() * (SIDES + 1)),
        indices: Vec::with_capacity(puffs.len() * SIDES * 3),
    };

    for (_, center, radius, col) in puffs {
        let to_eye = (eye_pos - center).normalize_or(Vec3::Z);
        let right = Vec3::Y.cross(to_eye).normalize_or(Vec3::X);
        let up = to_eye.cross(right).normalize_or(Vec3::Y);
        let shade_n = (to_eye + Vec3::Y * 0.35).normalize_or(to_eye).to_array();
        let center_c4 = [col[0], col[1], col[2], Look::Plain as u8];
        let rim_rgb = rgb_to_u8([
            col[0] as f32 * 0.92,
            col[1] as f32 * 0.93,
            col[2] as f32 * 0.95,
        ]);
        let rim_c4 = [rim_rgb[0], rim_rgb[1], rim_rgb[2], Look::Plain as u8];

        let base = m.vertices.len() as u32;
        m.vertices.push(Vertex {
            pos: center.to_array(),
            normal: shade_n,
            color: center_c4,
        });
        for s in 0..SIDES {
            let a = s as f32 / SIDES as f32 * TAU;
            // Subtle organic billowing oval per octagonal puff.
            let rx = radius * (1.0 + 0.08 * (a * 2.0).cos());
            let ry = radius * (0.86 + 0.08 * (a * 3.0).sin());
            let p = center + right * (a.cos() * rx) + up * (a.sin() * ry);
            m.vertices.push(Vertex {
                pos: p.to_array(),
                normal: shade_n,
                color: rim_c4,
            });
        }
        for s in 0..SIDES as u32 {
            let next = (s + 1) % SIDES as u32;
            m.indices.extend([base, base + 1 + s, base + 1 + next]);
        }
    }

    m
}
// ---------------------------------------------------------------------------

/// Adjusted terrain height for rendering Relay Depot without z-fighting
/// against the flat courtyard `Surface::Floor`.
fn gun_render_terrain_y(wx: f32, wz: f32) -> f32 {
    let lx = wx - GUN_ORIGIN.x;
    let lz = wz - GUN_ORIGIN.z;
    let mut y = depot_terrain_y(wx, wz);
    let in_courtyard = lx.abs() <= 13.8 && (-22.8..=6.8).contains(&lz);
    if in_courtyard || y.abs() < 0.012 {
        y -= 0.025;
    }
    y
}

fn gun_floodlight_positions() -> [Vec3; 6] {
    [
        GUN_ORIGIN + Vec3::new(-13.2, 0.0, -1.5),
        GUN_ORIGIN + Vec3::new(13.2, 0.0, -1.5),
        GUN_ORIGIN + Vec3::new(-13.2, 0.0, -10.5),
        GUN_ORIGIN + Vec3::new(13.2, 0.0, -10.5),
        GUN_ORIGIN + Vec3::new(-13.2, 0.0, -19.5),
        GUN_ORIGIN + Vec3::new(13.2, 0.0, -19.5),
    ]
}

fn gun_terrain_mesh() -> Mesh {
    let detail_noise = Noise2D::new(0xD390_5512);
    let lamp_spots = gun_floodlight_positions();
    let sodium_pools: Vec<(Vec3, f32, [f32; 3], f32)> = lamp_spots
        .iter()
        .map(|&p| (p + Vec3::Y * 0.5, 9.5, [255.0, 178.0, 74.0], 0.58))
        .collect();

    build_heightfield(
        HeightfieldGrid {
            nx: 36,
            nz: 34,
            x_min: GUN_ORIGIN.x - 44.0,
            x_max: GUN_ORIGIN.x + 44.0,
            z_min: GUN_ORIGIN.z - 48.0,
            z_max: GUN_ORIGIN.z + 24.0,
        },
        gun_render_terrain_y,
        |pos, normal| {
            let n = detail_noise.noise(pos.x as f64 * 0.08, pos.z as f64 * 0.08) as f32;
            let y = pos.y;
            let slope = 1.0 - normal.y.clamp(0.0, 1.0);

            let earth = [72.0 + n * 10.0, 70.0 + n * 9.0, 68.0 + n * 8.0];
            let basalt = [58.0 + n * 8.0, 66.0 + n * 9.0, 78.0 + n * 10.0];
            let crest = [96.0 + n * 10.0, 102.0 + n * 10.0, 114.0 + n * 10.0];

            let mut col = earth;
            let rock_t = (smoothstep(0.12, 0.34, slope as f64)
                .max(smoothstep(1.2, 5.0, y as f64) * 0.75)) as f32;
            col = lerp_rgb(col, basalt, rock_t);

            let crest_t = smoothstep(5.5, 10.5, y as f64) as f32;
            col = lerp_rgb(col, crest, crest_t);

            // Warm sodium-lamp vertex-color glow pools near depot perimeter lights.
            col = apply_light_pools(col, pos, &sodium_pools);

            let rgb = rgb_to_u8(col);
            [rgb[0], rgb[1], rgb[2], Look::Plain as u8]
        },
    )
}

/// Overhead industrial steel canopy ribs, columns, purlins, and warm sodium
/// work-light strips spanning Tinker-7's workshop bay.
fn gun_canopy_ribs() -> Mesh {
    let mut m = Mesh::default();
    let steel = [64, 72, 84];
    let trim = [94, 102, 114];
    let hazard = [224, 162, 44];
    let sodium = [255, 198, 102];

    let rib_zs = [3.6f32, -0.6, -4.8];
    let col_x = 12.45f32;
    let eave_y = 5.4f32;
    let ridge_y = 6.3f32;

    for &rz in &rib_zs {
        // Side columns outside the courtyard floor.
        for sx in [-1.0f32, 1.0] {
            let base = GUN_ORIGIN + Vec3::new(sx * col_x, 0.0, rz);
            m.append(
                &Mesh::cuboid(Vec3::new(0.22, 0.5 * eave_y, 0.22))
                    .transformed(Mat4::from_translation(base + Vec3::Y * (0.5 * eave_y)))
                    .painted(steel, Look::Metal),
            );
            // Hazard base collar on each column.
            m.append(
                &Mesh::cuboid(Vec3::new(0.28, 0.22, 0.28))
                    .transformed(Mat4::from_translation(base + Vec3::Y * 0.22))
                    .painted(hazard, Look::Plain),
            );
            // Pitched roof truss half-beam from eave to central ridge.
            let half_span = col_x * 0.5;
            let dy = ridge_y - eave_y;
            let len = (col_x * col_x + dy * dy).sqrt();
            let pitch = dy.atan2(col_x);
            m.append(
                &Mesh::cuboid(Vec3::new(0.5 * len, 0.16, 0.14))
                    .transformed(Mat4::from_rotation_translation(
                        Quat::from_rotation_z(-sx * pitch),
                        GUN_ORIGIN + Vec3::new(sx * half_span, 0.5 * (eave_y + ridge_y), rz),
                    ))
                    .painted(steel, Look::Metal),
            );
        }
        // Horizontal tie chord across the canopy span.
        m.append(
            &Mesh::cuboid(Vec3::new(col_x, 0.09, 0.09))
                .transformed(Mat4::from_translation(
                    GUN_ORIGIN + Vec3::new(0.0, eave_y, rz),
                ))
                .painted(trim, Look::Metal),
        );
        // Twin glowing sodium work-light bars hanging from the tie chord.
        for lx in [-4.5f32, 4.5] {
            m.append(
                &Mesh::cuboid(Vec3::new(0.95, 0.05, 0.12))
                    .transformed(Mat4::from_translation(
                        GUN_ORIGIN + Vec3::new(lx, eave_y - 0.14, rz),
                    ))
                    .painted(sodium, Look::Glow),
            );
        }
    }

    // Longitudinal purlins tying the canopy ribs together.
    let z_mid = 0.5 * (rib_zs[0] + rib_zs[2]);
    let z_half = 0.5 * (rib_zs[0] - rib_zs[2]) + 0.4;
    for &px in &[-col_x, -6.2, 0.0, 6.2, col_x] {
        let t = 1.0 - (px.abs() / col_x).clamp(0.0, 1.0);
        let py = eave_y + t * (ridge_y - eave_y) + 0.16;
        m.append(
            &Mesh::cuboid(Vec3::new(0.08, 0.08, z_half))
                .transformed(Mat4::from_translation(
                    GUN_ORIGIN + Vec3::new(px, py, z_mid),
                ))
                .painted(trim, Look::Metal),
        );
    }

    m
}

/// Six industrial sodium floodlight poles around the Relay Depot courtyard.
fn gun_floodlight_poles() -> Mesh {
    let mut m = Mesh::default();
    let concrete = [110, 114, 120];
    let steel = [72, 80, 92];
    let housing = [44, 50, 60];
    let sodium = [255, 190, 82];

    for pos in gun_floodlight_positions() {
        let inward_x = if pos.x < GUN_ORIGIN.x { 1.0 } else { -1.0 };
        let pole_h = 6.2;
        // Concrete base plinth.
        m.append(
            &Mesh::cuboid(Vec3::new(0.32, 0.30, 0.32))
                .transformed(Mat4::from_translation(pos + Vec3::Y * 0.30))
                .painted(concrete, Look::Wall),
        );
        // Steel light mast.
        m.append(
            &Mesh::cylinder(0.09, pole_h, 6)
                .transformed(Mat4::from_translation(pos + Vec3::Y * (0.5 * pole_h + 0.3)))
                .painted(steel, Look::Metal),
        );
        // Angled luminaire arm facing inward over the courtyard.
        let head = pos + Vec3::new(inward_x * 0.65, pole_h + 0.25, 0.0);
        m.append(
            &Mesh::cuboid(Vec3::new(0.45, 0.05, 0.05))
                .transformed(Mat4::from_translation(
                    pos + Vec3::new(inward_x * 0.35, pole_h + 0.25, 0.0),
                ))
                .painted(steel, Look::Metal),
        );
        // Floodlight reflector housing and glowing sodium lens.
        let tilt = Quat::from_rotation_z(inward_x * -0.45);
        m.append(
            &Mesh::cuboid(Vec3::new(0.28, 0.08, 0.42))
                .transformed(Mat4::from_rotation_translation(tilt, head))
                .painted(housing, Look::Metal),
        );
        m.append(
            &Mesh::cuboid(Vec3::new(0.22, 0.03, 0.34))
                .transformed(Mat4::from_rotation_translation(
                    tilt,
                    head + tilt * Vec3::new(0.0, -0.09, 0.0),
                ))
                .painted(sodium, Look::Glow),
        );
    }

    m
}

/// Concrete Jersey-style perimeter barriers framing the edges of the courtyard
/// (strictly outside the walkable floor `lx in [-12, 12], lz in [-20, 4]`).
fn gun_perimeter_barriers() -> Mesh {
    let mut m = Mesh::default();
    let concrete = [118, 122, 128];
    let dark_concrete = [88, 92, 98];
    let stripe = [218, 158, 42];

    let mut add_barrier = |center: Vec3, yaw: f32, half_len: f32| {
        let xf = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), center);
        // Wide concrete foot.
        m.append(
            &Mesh::cuboid(Vec3::new(half_len, 0.18, 0.28))
                .transformed(xf * Mat4::from_translation(Vec3::Y * 0.18))
                .painted(dark_concrete, Look::Wall),
        );
        // Upper tapered wall section.
        m.append(
            &Mesh::cuboid(Vec3::new(half_len * 0.98, 0.36, 0.16))
                .transformed(xf * Mat4::from_translation(Vec3::Y * 0.68))
                .painted(concrete, Look::Wall),
        );
        // Industrial amber reflective stripe along top shoulder.
        m.append(
            &Mesh::cuboid(Vec3::new(half_len * 0.72, 0.05, 0.175))
                .transformed(xf * Mat4::from_translation(Vec3::Y * 0.88))
                .painted(stripe, Look::Plain),
        );
    };

    // East & West courtyard edges (x = +/-12.55), leaving East rail gate (z in -17..-7) open.
    for sx in [-12.55f32, 12.55] {
        for &sz in &[-17.8f32, -13.2, -8.6, -4.0, 0.6] {
            if sx > 0.0 && (-16.8..=-7.2).contains(&sz) {
                continue;
            }
            add_barrier(GUN_ORIGIN + Vec3::new(sx, 0.0, sz), FRAC_PI_2, 1.9);
        }
    }
    // Far north back perimeter (z = -20.55) and behind start (z = 4.55).
    for &sz in &[-20.55f32, 4.55] {
        for &sx in &[-9.0f32, -4.5, 0.0, 4.5, 9.0] {
            add_barrier(GUN_ORIGIN + Vec3::new(sx, 0.0, sz), 0.0, 1.9);
        }
    }

    m
}

/// Builds a procedural steel lattice relay communication tower/pylon grounded
/// at `base_pos`.
fn relay_tower(base_pos: Vec3, height: f32, yaw: f32) -> Mesh {
    let mut m = Mesh::default();
    let steel = [74, 84, 96];
    let dish = [148, 158, 170];
    let beacon_amber = [255, 138, 42];
    let beacon_cyan = [76, 224, 255];

    let xf = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), base_pos);
    let base_spread = height * 0.14;
    let top_spread = height * 0.035;

    // 4 inclined corner legs.
    for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let p0 = Vec3::new(sx * base_spread, -0.3, sz * base_spread);
        let p1 = Vec3::new(sx * top_spread, height, sz * top_spread);
        let dir = p1 - p0;
        let len = dir.length();
        let mid = 0.5 * (p0 + p1);
        let rot = Quat::from_rotation_arc(Vec3::Y, dir / len);
        m.append(
            &Mesh::cuboid(Vec3::new(0.11, 0.5 * len, 0.11))
                .transformed(xf * Mat4::from_rotation_translation(rot, mid))
                .painted(steel, Look::Metal),
        );
    }

    // Horizontal cross-bracing rings at 3 tiers.
    for tier in [0.28f32, 0.58, 0.86] {
        let s = base_spread + (top_spread - base_spread) * tier;
        let y = height * tier;
        for sz in [-s, s] {
            m.append(
                &Mesh::cuboid(Vec3::new(s, 0.07, 0.07))
                    .transformed(xf * Mat4::from_translation(Vec3::new(0.0, y, sz)))
                    .painted(steel, Look::Metal),
            );
        }
        for sx in [-s, s] {
            m.append(
                &Mesh::cuboid(Vec3::new(0.07, 0.07, s))
                    .transformed(xf * Mat4::from_translation(Vec3::new(sx, y, 0.0)))
                    .painted(steel, Look::Metal),
            );
        }
    }

    // Relay platform, microwave drum dish, spire mast, and glowing warning beacons.
    m.append(
        &Mesh::cuboid(Vec3::new(top_spread + 0.55, 0.12, top_spread + 0.55))
            .transformed(xf * Mat4::from_translation(Vec3::Y * height))
            .painted(steel, Look::Metal),
    );
    m.append(
        &Mesh::cylinder(0.68, 0.28, 8)
            .transformed(
                xf * Mat4::from_rotation_translation(
                    Quat::from_rotation_x(FRAC_PI_2),
                    Vec3::new(0.0, height - 1.1, top_spread + 0.45),
                ),
            )
            .painted(dish, Look::Metal),
    );
    m.append(
        &Mesh::cylinder(0.07, 3.4, 6)
            .transformed(xf * Mat4::from_translation(Vec3::Y * (height + 1.7)))
            .painted(steel, Look::Metal),
    );
    m.append(
        &Mesh::sphere(0.22, 4, 6)
            .transformed(xf * Mat4::from_translation(Vec3::Y * (height + 3.5)))
            .painted(beacon_amber, Look::Glow),
    );
    m.append(
        &Mesh::cuboid(Vec3::new(0.55, 0.08, 0.08))
            .transformed(xf * Mat4::from_translation(Vec3::new(0.0, height + 0.4, 0.0)))
            .painted(beacon_cyan, Look::Glow),
    );

    m
}

/// Places 5 relay communication towers/pylons and ~20 angular twilight basalt
/// boulders on the hills surrounding Relay Depot.
fn gun_towers_and_boulders() -> Mesh {
    let mut m = Mesh::default();

    // 5 prominent relay towers silhouetting the twilight hills.
    let tower_specs = [
        (Vec2::new(-24.0, -30.0), 14.5f32, 0.35f32),
        (Vec2::new(25.0, -32.0), 16.0, -0.45),
        (Vec2::new(0.0, -38.0), 18.0, 0.0),
        (Vec2::new(-30.0, -6.0), 13.0, 1.1),
        (Vec2::new(29.0, -4.0), 13.5, -1.2),
    ];
    for (local, height, yaw) in tower_specs {
        let wx = GUN_ORIGIN.x + local.x;
        let wz = GUN_ORIGIN.z + local.y;
        let y = depot_terrain_y(wx, wz);
        m.append(&relay_tower(Vec3::new(wx, y, wz), height, yaw));
    }

    // 20 angular twilight basalt boulders outside the courtyard & playable paths.
    let mut rng = Mulberry32::new(0xD390_2026);
    let mut placed = Vec::with_capacity(20);
    let mut attempts = 0;
    while placed.len() < 20 && attempts < 800 {
        attempts += 1;
        let lx = rand_range(&mut rng, -36.0, 36.0);
        let lz = rand_range(&mut rng, -42.0, 18.0);
        // Strictly outside the courtyard & barrier perimeter.
        if lx.abs() < 15.2 && (-23.0..=7.2).contains(&lz) {
            continue;
        }
        let pos2 = Vec2::new(lx, lz);
        if placed.iter().any(|&p: &Vec2| p.distance(pos2) < 3.6) {
            continue;
        }
        placed.push(pos2);

        let wx = GUN_ORIGIN.x + lx;
        let wz = GUN_ORIGIN.z + lz;
        let y = depot_terrain_y(wx, wz);
        let rx = rand_range(&mut rng, 0.85, 2.3);
        let ry = rand_range(&mut rng, 0.60, 1.65);
        let rz = rand_range(&mut rng, 0.85, 2.2);
        let yaw = rand_range(&mut rng, 0.0, TAU);
        let tone = rand_range(&mut rng, 62.0, 94.0);
        let col = rgb_to_u8([tone, tone + 6.0, tone + 14.0]);
        let rock_seed = 0x7200_u32.wrapping_add(placed.len() as u32 * 131);
        let rock = angular_boulder(rx, ry, rz, rock_seed, col).transformed(
            Mat4::from_rotation_translation(
                Quat::from_rotation_y(yaw),
                Vec3::new(wx, y + ry * 0.28, wz),
            ),
        );
        m.append(&rock);
    }

    m
}

/// Perimeter industrial security walls & slatted metal fences around
/// `lx = ±12.85`, `lz = -20.8..+4.8`, with clear bay openings for the East
/// rail gate (`lz ∈ -17..-7`) and North service gate (`lx ∈ -3.2..+3.2`).
fn gun_perimeter_security_fences() -> Mesh {
    let mut m = Mesh::default();
    let concrete = [98, 104, 112];
    let steel = [64, 72, 82];
    let slat = [84, 92, 102];
    let hazard = [222, 162, 46];
    let amber_glow = [255, 174, 58];

    // Helper: builds one slatted security fence bay between two ground points.
    let add_fence_bay = |m: &mut Mesh, a_local: Vec3, b_local: Vec3, height: f32, slats: usize| {
        let a = GUN_ORIGIN + a_local;
        let b = GUN_ORIGIN + b_local;
        let d = b - a;
        let len = d.length();
        if len < 0.3 {
            return;
        }
        let yaw = d.x.atan2(d.z);
        let rot = Quat::from_rotation_y(yaw);
        let mid = 0.5 * (a + b);

        // Low concrete footing curb.
        m.append(
            &Mesh::cuboid(Vec3::new(0.14, 0.32, 0.5 * len))
                .transformed(Mat4::from_rotation_translation(rot, mid + Vec3::Y * 0.32))
                .painted(concrete, Look::Wall),
        );
        // End steel posts.
        for end in [a, b] {
            m.append(
                &Mesh::cuboid(Vec3::new(0.08, 0.5 * height, 0.08))
                    .transformed(Mat4::from_rotation_translation(
                        rot,
                        end + Vec3::Y * (0.5 * height),
                    ))
                    .painted(steel, Look::Metal),
            );
        }
        // Horizontal upper & middle stringer rails.
        for ry in [0.95f32, height - 0.16] {
            m.append(
                &Mesh::cuboid(Vec3::new(0.045, 0.055, 0.5 * len))
                    .transformed(Mat4::from_rotation_translation(rot, mid + Vec3::Y * ry))
                    .painted(steel, Look::Metal),
            );
        }
        // Vertical industrial louver slats across the bay.
        let slat_h = height - 0.72;
        for i in 1..=slats {
            let t = i as f32 / (slats + 1) as f32;
            let p = a.lerp(b, t);
            m.append(
                &Mesh::cuboid(Vec3::new(0.032, 0.5 * slat_h, 0.09))
                    .transformed(Mat4::from_rotation_translation(
                        rot,
                        p + Vec3::Y * (0.64 + 0.5 * slat_h),
                    ))
                    .painted(slat, Look::Metal),
            );
        }
    };

    // West perimeter fence (continuous industrial slatted wall, lx = -12.9).
    let west_zs = [-20.8f32, -16.6, -12.4, -8.2, -4.0, 0.4, 4.8];
    for w in west_zs.windows(2) {
        add_fence_bay(
            &mut m,
            Vec3::new(-12.9, 0.0, w[0]),
            Vec3::new(-12.9, 0.0, w[1]),
            3.5,
            4,
        );
    }

    // East perimeter fence (lx = +12.9), with open East rail gate at z in -17..-7.
    add_fence_bay(
        &mut m,
        Vec3::new(12.9, 0.0, -20.8),
        Vec3::new(12.9, 0.0, -17.0),
        3.5,
        4,
    );
    add_fence_bay(
        &mut m,
        Vec3::new(12.9, 0.0, -7.0),
        Vec3::new(12.9, 0.0, -3.2),
        3.5,
        4,
    );
    add_fence_bay(
        &mut m,
        Vec3::new(12.9, 0.0, -3.2),
        Vec3::new(12.9, 0.0, 0.8),
        3.5,
        4,
    );
    add_fence_bay(
        &mut m,
        Vec3::new(12.9, 0.0, 0.8),
        Vec3::new(12.9, 0.0, 4.8),
        3.5,
        4,
    );

    // Heavy East rail gate pylons & amber warning beacons framing z = -17.0 and -7.0.
    for gz in [-17.0f32, -7.0] {
        let base = GUN_ORIGIN + Vec3::new(12.9, 0.0, gz);
        m.append(
            &Mesh::cuboid(Vec3::new(0.22, 2.2, 0.22))
                .transformed(Mat4::from_translation(base + Vec3::Y * 2.2))
                .painted(steel, Look::Metal),
        );
        m.append(
            &Mesh::cuboid(Vec3::new(0.25, 0.25, 0.25))
                .transformed(Mat4::from_translation(base + Vec3::Y * 1.45))
                .painted(hazard, Look::Plain),
        );
        m.append(
            &Mesh::cuboid(Vec3::new(0.14, 0.14, 0.14))
                .transformed(Mat4::from_translation(base + Vec3::Y * 4.52))
                .painted(amber_glow, Look::Glow),
        );
    }

    // North perimeter upper security fence (lz = -20.8, rises cleanly above the 4.4 m backstop)
    // with a wide North service gate opening at lx in -3.2..+3.2.
    add_fence_bay(
        &mut m,
        Vec3::new(-12.9, 0.0, -20.8),
        Vec3::new(-8.0, 0.0, -20.8),
        5.1,
        4,
    );
    add_fence_bay(
        &mut m,
        Vec3::new(-8.0, 0.0, -20.8),
        Vec3::new(-3.2, 0.0, -20.8),
        5.1,
        4,
    );
    add_fence_bay(
        &mut m,
        Vec3::new(3.2, 0.0, -20.8),
        Vec3::new(8.0, 0.0, -20.8),
        5.1,
        4,
    );
    add_fence_bay(
        &mut m,
        Vec3::new(8.0, 0.0, -20.8),
        Vec3::new(12.9, 0.0, -20.8),
        5.1,
        4,
    );

    // North service gate overhead steel gantry frame (x = +/-3.2, top beam y = 5.45).
    for sx in [-3.2f32, 3.2] {
        let base = GUN_ORIGIN + Vec3::new(sx, 0.0, -20.8);
        m.append(
            &Mesh::cuboid(Vec3::new(0.24, 2.75, 0.24))
                .transformed(Mat4::from_translation(base + Vec3::Y * 2.75))
                .painted(steel, Look::Metal),
        );
        m.append(
            &Mesh::cuboid(Vec3::new(0.15, 0.15, 0.15))
                .transformed(Mat4::from_translation(base + Vec3::Y * 5.65))
                .painted(amber_glow, Look::Glow),
        );
    }
    m.append(
        &Mesh::cuboid(Vec3::new(3.45, 0.22, 0.22))
            .transformed(Mat4::from_translation(
                GUN_ORIGIN + Vec3::new(0.0, 5.38, -20.8),
            ))
            .painted(steel, Look::Metal),
    );
    m.append(
        &Mesh::cuboid(Vec3::new(2.8, 0.08, 0.24))
            .transformed(Mat4::from_translation(
                GUN_ORIGIN + Vec3::new(0.0, 5.20, -20.8),
            ))
            .painted(hazard, Look::Plain),
    );

    m
}

/// Steel rail track spur (`lx = +10.2`, `lz = -24..+4`) with wooden sleepers,
/// parallel steel I-rails, bumper stop, and a detailed parked weathered boxcar
/// (`lx = +10.25`, `lz = -15.5..-8.5`) clear of the distant shelf and all drones.
fn gun_rail_spur_and_boxcar() -> Mesh {
    let mut m = Mesh::default();
    let track_x = 10.2f32;
    let rail_half_gauge = 0.68f32;
    let sleeper_col = [78, 56, 42];
    let rail_steel = [118, 126, 136];
    let dark_steel = [52, 58, 66];
    let box_rust = [132, 68, 48];
    let box_rib = [104, 52, 38];
    let door_col = [92, 54, 44];
    let roof_col = [72, 76, 84];
    let stripe_col = [218, 166, 52];
    let marker_red = [242, 76, 56];

    // 1. Wooden rail sleepers along the spur (skipping right under the North wall z = -19.8).
    let mut sz = -23.6f32;
    while sz <= 3.85 {
        if !(-20.25..=-19.35).contains(&sz) {
            let wy = if sz < -20.0 {
                gun_render_terrain_y(GUN_ORIGIN.x + track_x, GUN_ORIGIN.z + sz).max(0.0)
            } else {
                0.0
            };
            m.append(
                &Mesh::cuboid(Vec3::new(0.96, 0.032, 0.095))
                    .transformed(Mat4::from_translation(
                        GUN_ORIGIN + Vec3::new(track_x, wy + 0.032, sz),
                    ))
                    .painted(sleeper_col, Look::Wood),
            );
        }
        sz += 0.92;
    }

    // 2. Twin parallel steel I-rails (courtyard run + north exterior run).
    for side in [-1.0f32, 1.0] {
        let rx = track_x + side * rail_half_gauge;
        // Courtyard rails: z = -19.5..+3.9.
        m.append(
            &Mesh::cuboid(Vec3::new(0.045, 0.048, 11.7))
                .transformed(Mat4::from_translation(
                    GUN_ORIGIN + Vec3::new(rx, 0.112, -7.8),
                ))
                .painted(rail_steel, Look::Metal),
        );
        // Exterior approach rails: z = -24.0..-20.1.
        m.append(
            &Mesh::cuboid(Vec3::new(0.045, 0.048, 1.95))
                .transformed(Mat4::from_translation(
                    GUN_ORIGIN + Vec3::new(rx, 0.112, -22.05),
                ))
                .painted(rail_steel, Look::Metal),
        );
    }

    // 3. Heavy rail end bumper stop at z = +3.65.
    let bumper = GUN_ORIGIN + Vec3::new(track_x, 0.0, 3.65);
    for side in [-1.0f32, 1.0] {
        m.append(
            &Mesh::cuboid(Vec3::new(0.08, 0.48, 0.08))
                .transformed(Mat4::from_rotation_translation(
                    Quat::from_rotation_x(-0.35),
                    bumper + Vec3::new(side * rail_half_gauge, 0.46, -0.10),
                ))
                .painted(dark_steel, Look::Metal),
        );
    }
    m.append(
        &Mesh::cuboid(Vec3::new(0.92, 0.14, 0.10))
            .transformed(Mat4::from_translation(bumper + Vec3::new(0.0, 0.78, -0.28)))
            .painted(stripe_col, Look::Plain),
    );

    // 4. Parked weathered freight boxcar (cx = +10.25, z = -15.5..-8.5 -> length 7.0 m).
    let car_c = GUN_ORIGIN + Vec3::new(10.25, 0.0, -12.0);
    let half_w = 1.05f32;
    let half_l = 3.50f32;

    // Steel chassis underframe & end couplers.
    m.append(
        &Mesh::cuboid(Vec3::new(half_w - 0.06, 0.14, half_l + 0.08))
            .transformed(Mat4::from_translation(car_c + Vec3::Y * 0.78))
            .painted(dark_steel, Look::Metal),
    );
    for end_z in [-half_l - 0.24, half_l + 0.24] {
        m.append(
            &Mesh::cuboid(Vec3::new(0.18, 0.11, 0.20))
                .transformed(Mat4::from_translation(car_c + Vec3::new(0.0, 0.76, end_z)))
                .painted(dark_steel, Look::Metal),
        );
    }

    // Twin bogie trucks & steel rail wheelsets.
    for truck_z in [-2.35f32, 2.35] {
        m.append(
            &Mesh::cuboid(Vec3::new(rail_half_gauge + 0.16, 0.16, 0.85))
                .transformed(Mat4::from_translation(
                    car_c + Vec3::new(0.0, 0.44, truck_z),
                ))
                .painted(dark_steel, Look::Metal),
        );
        for axle_dz in [-0.52f32, 0.52] {
            for side in [-1.0f32, 1.0] {
                m.append(
                    &Mesh::cylinder(0.28, 0.12, 8)
                        .transformed(Mat4::from_rotation_translation(
                            Quat::from_rotation_z(FRAC_PI_2),
                            car_c + Vec3::new(side * rail_half_gauge, 0.42, truck_z + axle_dz),
                        ))
                        .painted(rail_steel, Look::Metal),
                );
            }
        }
    }

    // Main weathered rust-oxide boxcar body (y = 0.92..3.06).
    m.append(
        &Mesh::cuboid(Vec3::new(half_w, 1.07, half_l))
            .transformed(Mat4::from_translation(car_c + Vec3::Y * 1.99))
            .painted(box_rust, Look::Wall),
    );
    // Lower dark-iron skirt trim & upper fascia trim.
    m.append(
        &Mesh::cuboid(Vec3::new(half_w + 0.03, 0.11, half_l + 0.02))
            .transformed(Mat4::from_translation(car_c + Vec3::Y * 0.98))
            .painted(dark_steel, Look::Metal),
    );

    // Corrugated vertical steel ribs along West & East sides.
    for &rz in &[-3.1f32, -2.35, -1.6, 1.6, 2.35, 3.1] {
        for side in [-1.0f32, 1.0] {
            m.append(
                &Mesh::cuboid(Vec3::new(0.04, 1.02, 0.055))
                    .transformed(Mat4::from_translation(
                        car_c + Vec3::new(side * (half_w + 0.03), 2.02, rz),
                    ))
                    .painted(box_rib, Look::Metal),
            );
        }
    }

    // Center sliding freight door on West side (facing courtyard) with tracks & safety stripe.
    let door_x = -(half_w + 0.055);
    m.append(
        &Mesh::cuboid(Vec3::new(0.055, 0.96, 1.10))
            .transformed(Mat4::from_translation(car_c + Vec3::new(door_x, 1.98, 0.0)))
            .painted(door_col, Look::Metal),
    );
    for track_y in [1.02f32, 2.95] {
        m.append(
            &Mesh::cuboid(Vec3::new(0.06, 0.045, 2.05))
                .transformed(Mat4::from_translation(
                    car_c + Vec3::new(door_x - 0.02, track_y, 0.35),
                ))
                .painted(dark_steel, Look::Metal),
        );
    }
    // Weathered industrial hazard stripe along boxcar flank.
    m.append(
        &Mesh::cuboid(Vec3::new(0.02, 0.09, half_l - 0.15))
            .transformed(Mat4::from_translation(
                car_c + Vec3::new(-(half_w + 0.02), 1.32, 0.0),
            ))
            .painted(stripe_col, Look::Plain),
    );

    // Slightly pitched steel roof + raised roof catwalk.
    m.append(
        &Mesh::cuboid(Vec3::new(half_w + 0.08, 0.09, half_l + 0.10))
            .transformed(Mat4::from_translation(car_c + Vec3::Y * 3.12))
            .painted(roof_col, Look::Metal),
    );
    m.append(
        &Mesh::cuboid(Vec3::new(0.32, 0.04, half_l + 0.04))
            .transformed(Mat4::from_translation(car_c + Vec3::Y * 3.24))
            .painted(dark_steel, Look::Metal),
    );

    // South end climb ladder & red marker reflectors visible from workshop start.
    for lx_off in [-0.62f32, -0.30] {
        m.append(
            &Mesh::cuboid(Vec3::new(0.025, 1.08, 0.025))
                .transformed(Mat4::from_translation(
                    car_c + Vec3::new(lx_off, 2.04, half_l + 0.07),
                ))
                .painted(dark_steel, Look::Metal),
        );
    }
    for rung in 0..5 {
        m.append(
            &Mesh::cuboid(Vec3::new(0.17, 0.02, 0.02))
                .transformed(Mat4::from_translation(
                    car_c + Vec3::new(-0.46, 1.20 + rung as f32 * 0.42, half_l + 0.07),
                ))
                .painted(dark_steel, Look::Metal),
        );
    }
    for sx in [-0.78f32, 0.78] {
        m.append(
            &Mesh::cuboid(Vec3::new(0.07, 0.07, 0.04))
                .transformed(Mat4::from_translation(
                    car_c + Vec3::new(sx, 2.75, half_l + 0.04),
                ))
                .painted(marker_red, Look::Glow),
        );
    }

    m
}

/// Industrial shelving racks loaded with boxes, crates, and drums along the
/// West/NW bay (`lx ≈ -11.0`, `lz ≈ -18..-8`) and NE corner (`lx ≈ +11.2`, `lz ≈ -19..-17`
/// plus North-East back bay).
fn gun_shelving_racks() -> Mesh {
    let mut m = Mesh::default();
    let frame_steel = [62, 72, 86];
    let shelf_deck = [94, 100, 108];
    let crate_wood = [154, 112, 68];
    let box_olive = [78, 96, 72];
    let box_tan = [166, 144, 104];
    let drum_blue = [54, 102, 138];
    let drum_rust = [148, 72, 50];

    let mut add_rack = |center_local: Vec3,
                        half_x: f32,
                        half_z: f32,
                        height: f32,
                        variant: usize| {
        let base = GUN_ORIGIN + center_local;
        // 4 upright steel posts.
        for sx in [-1.0f32, 1.0] {
            for sz in [-1.0f32, 1.0] {
                m.append(
                    &Mesh::cuboid(Vec3::new(0.045, 0.5 * height, 0.045))
                        .transformed(Mat4::from_translation(
                            base + Vec3::new(
                                sx * (half_x - 0.05),
                                0.5 * height,
                                sz * (half_z - 0.05),
                            ),
                        ))
                        .painted(frame_steel, Look::Metal),
                );
            }
        }
        // 3 horizontal shelf decks + stocked cargo on each tier.
        let tiers = [0.85f32, 1.80, 2.75];
        for (ti, &ty) in tiers.iter().enumerate() {
            m.append(
                &Mesh::cuboid(Vec3::new(half_x, 0.035, half_z))
                    .transformed(Mat4::from_translation(base + Vec3::Y * ty))
                    .painted(shelf_deck, Look::Metal),
            );
            // Populate along the longer horizontal axis of the rack.
            let along_z = half_z >= half_x;
            let span = if along_z { half_z } else { half_x };
            let depth = if along_z { half_x } else { half_z };
            for slot in [-0.55f32, 0.0, 0.55] {
                let kind = (variant
                    + ti * 2
                    + if slot < 0.0 {
                        0
                    } else if slot > 0.0 {
                        2
                    } else {
                        1
                    })
                    % 4;
                let offset = if along_z {
                    Vec3::new(0.0, ty + 0.035, slot * span)
                } else {
                    Vec3::new(slot * span, ty + 0.035, 0.0)
                };
                match kind {
                    0 => {
                        let bh = 0.28f32;
                        m.append(
                            &Mesh::cuboid(Vec3::new(depth * 0.72, bh, depth * 0.78))
                                .transformed(Mat4::from_translation(base + offset + Vec3::Y * bh))
                                .painted(crate_wood, Look::Wood),
                        );
                    }
                    1 => {
                        let bh = 0.22f32;
                        m.append(
                            &Mesh::cuboid(Vec3::new(depth * 0.68, bh, depth * 0.65))
                                .transformed(Mat4::from_translation(base + offset + Vec3::Y * bh))
                                .painted(box_olive, Look::Plain),
                        );
                    }
                    2 => {
                        let bh = 0.30f32;
                        let r = (depth * 0.58).min(0.24);
                        let col = if (variant + ti).is_multiple_of(2) {
                            drum_blue
                        } else {
                            drum_rust
                        };
                        m.append(
                            &Mesh::cylinder(r, 2.0 * bh, 8)
                                .transformed(Mat4::from_translation(base + offset + Vec3::Y * bh))
                                .painted(col, Look::Metal),
                        );
                    }
                    _ => {
                        let bh = 0.20f32;
                        m.append(
                            &Mesh::cuboid(Vec3::new(depth * 0.65, bh, depth * 0.74))
                                .transformed(Mat4::from_translation(base + offset + Vec3::Y * bh))
                                .painted(box_tan, Look::Plain),
                        );
                    }
                }
            }
        }
    };

    // West / NW bay: 3 heavy warehouse racks hugging inside the West retaining wall.
    add_rack(Vec3::new(-11.0, 0.0, -17.2), 0.44, 1.38, 3.25, 0);
    add_rack(Vec3::new(-11.0, 0.0, -13.7), 0.44, 1.38, 3.25, 1);
    add_rack(Vec3::new(-11.0, 0.0, -10.2), 0.44, 1.38, 3.25, 2);

    // NE corner rack (narrow bay tucked east of rail tracks) + North-East back-wall rack.
    add_rack(Vec3::new(11.18, 0.0, -17.9), 0.32, 1.25, 3.20, 3);
    add_rack(Vec3::new(7.4, 0.0, -19.05), 1.45, 0.42, 3.25, 1);

    m
}

/// Appends a sagging catenary cable between world points `a` and `b`.
fn append_catenary_cable(
    m: &mut Mesh,
    a: Vec3,
    b: Vec3,
    sag: f32,
    radius: f32,
    segments: usize,
    color: [u8; 3],
) {
    let sample = |i: usize| -> Vec3 {
        let t = i as f32 / segments as f32;
        let p = a.lerp(b, t);
        let drop = 4.0 * sag * t * (1.0 - t);
        p - Vec3::Y * drop
    };
    for i in 0..segments {
        let p0 = sample(i);
        let p1 = sample(i + 1);
        let d = p1 - p0;
        let len = d.length();
        if len < 1e-4 {
            continue;
        }
        let rot = Quat::from_rotation_arc(Vec3::Y, d / len);
        let mid = 0.5 * (p0 + p1);
        m.append(
            &Mesh::cuboid(Vec3::new(radius, 0.5 * len + radius * 0.5, radius))
                .transformed(Mat4::from_rotation_translation(rot, mid))
                .painted(color, Look::Metal),
        );
    }
}

/// Heavy overhead & perimeter utility pipe runs with collars and sagging
/// overhead power cables connecting the canopy to floodlights, relay towers,
/// and the West control booth.
fn gun_pipes_and_cables() -> Mesh {
    let mut m = Mesh::default();
    let pipe_steel = [86, 98, 110];
    let pipe_rust = [118, 86, 66];
    let collar_amber = [214, 152, 46];
    let collar_cyan = [66, 178, 206];
    let cable_dark = [36, 40, 48];

    // 1. West perimeter dual utility pipe run (lx = -11.45, y = 1.68 & 2.04, lz = -19.2..+3.5).
    for (py, pcol, ccol) in [
        (1.68f32, pipe_steel, collar_cyan),
        (2.04, pipe_rust, collar_amber),
    ] {
        m.append(
            &Mesh::cylinder(0.085, 22.7, 6)
                .transformed(Mat4::from_rotation_translation(
                    Quat::from_rotation_x(FRAC_PI_2),
                    GUN_ORIGIN + Vec3::new(-11.45, py, -7.85),
                ))
                .painted(pcol, Look::Metal),
        );
        for &cz in &[-17.5f32, -13.0, -8.5, -4.0, 0.5] {
            m.append(
                &Mesh::cuboid(Vec3::new(0.125, 0.125, 0.08))
                    .transformed(Mat4::from_translation(
                        GUN_ORIGIN + Vec3::new(-11.45, py, cz),
                    ))
                    .painted(ccol, Look::Plain),
            );
        }
    }

    // 2. North backstop wall horizontal utility pipe run (lz = -19.42, y = 3.55 & 3.92).
    for (py, pcol, ccol) in [
        (3.55f32, pipe_steel, collar_cyan),
        (3.92, pipe_rust, collar_amber),
    ] {
        m.append(
            &Mesh::cylinder(0.09, 22.8, 6)
                .transformed(Mat4::from_rotation_translation(
                    Quat::from_rotation_z(FRAC_PI_2),
                    GUN_ORIGIN + Vec3::new(0.0, py, -19.42),
                ))
                .painted(pcol, Look::Metal),
        );
        for &cx in &[-9.0f32, -4.5, 0.0, 4.5, 9.0] {
            m.append(
                &Mesh::cuboid(Vec3::new(0.08, 0.13, 0.13))
                    .transformed(Mat4::from_translation(
                        GUN_ORIGIN + Vec3::new(cx, py, -19.42),
                    ))
                    .painted(ccol, Look::Plain),
            );
        }
    }

    // 3. Overhead canopy cross-span pipe (lz = -4.62, y = 5.08) + vertical risers to Control Booth.
    m.append(
        &Mesh::cylinder(0.095, 24.4, 6)
            .transformed(Mat4::from_rotation_translation(
                Quat::from_rotation_z(FRAC_PI_2),
                GUN_ORIGIN + Vec3::new(0.0, 5.08, -4.62),
            ))
            .painted(pipe_steel, Look::Metal),
    );
    for &cx in &[-9.0f32, -4.5, 0.0, 4.5, 9.0] {
        m.append(
            &Mesh::cuboid(Vec3::new(0.09, 0.14, 0.14))
                .transformed(Mat4::from_translation(
                    GUN_ORIGIN + Vec3::new(cx, 5.08, -4.62),
                ))
                .painted(collar_amber, Look::Plain),
        );
    }
    // Vertical coolant & conduit drops from canopy into West Control Booth roof (behind Breaker/Valve),
    // with horizontal elbow stubs tying cleanly back into the overhead cross-pipe at lz = -4.62.
    for &(rx, col) in &[(-4.45f32, pipe_steel), (-3.85, pipe_rust)] {
        m.append(
            &Mesh::cylinder(0.075, 2.26, 6)
                .transformed(Mat4::from_translation(
                    GUN_ORIGIN + Vec3::new(rx, 3.95, -3.55),
                ))
                .painted(col, Look::Metal),
        );
        m.append(
            &Mesh::cylinder(0.075, 1.14, 6)
                .transformed(Mat4::from_rotation_translation(
                    Quat::from_rotation_x(FRAC_PI_2),
                    GUN_ORIGIN + Vec3::new(rx, 5.08, -4.08),
                ))
                .painted(col, Look::Metal),
        );
        for &(ey, ez) in &[(3.45f32, -3.55f32), (5.08, -3.55)] {
            m.append(
                &Mesh::cuboid(Vec3::new(0.11, 0.11, 0.11))
                    .transformed(Mat4::from_translation(GUN_ORIGIN + Vec3::new(rx, ey, ez)))
                    .painted(collar_cyan, Look::Plain),
            );
        }
    }

    // 4. Sagging overhead catenary power cables connecting canopy -> floodlights -> relay towers.
    let nw_tower_top = {
        let wx = GUN_ORIGIN.x - 24.0;
        let wz = GUN_ORIGIN.z - 30.0;
        Vec3::new(wx, depot_terrain_y(wx, wz) + 12.0, wz)
    };
    let ne_tower_top = {
        let wx = GUN_ORIGIN.x + 25.0;
        let wz = GUN_ORIGIN.z - 32.0;
        Vec3::new(wx, depot_terrain_y(wx, wz) + 13.0, wz)
    };
    let north_tower_top = {
        let wx = GUN_ORIGIN.x;
        let wz = GUN_ORIGIN.z - 38.0;
        Vec3::new(wx, depot_terrain_y(wx, wz) + 14.8, wz)
    };

    let cables = [
        (
            GUN_ORIGIN + Vec3::new(-12.45, 5.4, -4.8),
            GUN_ORIGIN + Vec3::new(-13.2, 6.2, -10.5),
            0.45f32,
        ),
        (
            GUN_ORIGIN + Vec3::new(-13.2, 6.2, -10.5),
            GUN_ORIGIN + Vec3::new(-13.2, 6.2, -19.5),
            0.65,
        ),
        (
            GUN_ORIGIN + Vec3::new(-13.2, 6.2, -19.5),
            nw_tower_top,
            1.25,
        ),
        (
            GUN_ORIGIN + Vec3::new(12.45, 5.4, -4.8),
            GUN_ORIGIN + Vec3::new(13.2, 6.2, -10.5),
            0.45,
        ),
        (
            GUN_ORIGIN + Vec3::new(13.2, 6.2, -10.5),
            GUN_ORIGIN + Vec3::new(13.2, 6.2, -19.5),
            0.65,
        ),
        (GUN_ORIGIN + Vec3::new(13.2, 6.2, -19.5), ne_tower_top, 1.25),
        (
            GUN_ORIGIN + Vec3::new(0.0, 6.25, -4.8),
            GUN_ORIGIN + Vec3::new(0.0, 5.45, -20.8),
            0.95,
        ),
        (
            GUN_ORIGIN + Vec3::new(0.0, 5.45, -20.8),
            north_tower_top,
            1.35,
        ),
        (
            GUN_ORIGIN + Vec3::new(-6.2, 5.85, -4.8),
            GUN_ORIGIN + Vec3::new(-3.5, 2.90, -3.55),
            0.35,
        ),
    ];
    for (a, b, sag) in cables {
        append_catenary_cable(&mut m, a, b, sag, 0.026, 7, cable_dark);
    }

    m
}

/// Lit Relay Power Control Booth framing the West workshop bay behind & around
/// the Breaker Cabinet (`lx = -2.8`) and Coolant Valve (`lx = -3.75`), open
/// toward the courtyard (`+Z`) so `POWER_LEVER_AT`, `COOLANT_VALVE_AT`, and
/// `BREAKER_CABINET` door swing stay 100% physically clear.
fn gun_control_booth() -> Mesh {
    let mut m = Mesh::default();
    let wall_dark = [56, 64, 76];
    let frame_steel = [76, 86, 98];
    let console_body = [44, 50, 60];
    let hazard = [224, 166, 48];
    let screen_cyan = [68, 224, 248];
    let screen_amber = [255, 176, 62];
    let led_green = [74, 232, 118];
    let canopy_glow = [196, 238, 255];

    // Back bulkhead wall strictly behind Breaker Cabinet & Coolant Valve (z = -4.15..-3.95).
    m.append(
        &Mesh::cuboid(Vec3::new(1.36, 1.38, 0.10))
            .transformed(Mat4::from_translation(
                GUN_ORIGIN + Vec3::new(-3.54, 1.38, -4.05),
            ))
            .painted(wall_dark, Look::Wall),
    );
    // West side cheek wall (lx = -4.80, well west of Coolant Valve wall at -4.17).
    m.append(
        &Mesh::cuboid(Vec3::new(0.10, 1.38, 0.92))
            .transformed(Mat4::from_translation(
                GUN_ORIGIN + Vec3::new(-4.80, 1.38, -3.22),
            ))
            .painted(wall_dark, Look::Wall),
    );
    // East rear corner pillar (lx = -2.24, strictly behind Breaker Cabinet z = -2.84).
    m.append(
        &Mesh::cuboid(Vec3::new(0.10, 1.38, 0.48))
            .transformed(Mat4::from_translation(
                GUN_ORIGIN + Vec3::new(-2.24, 1.38, -3.56),
            ))
            .painted(frame_steel, Look::Metal),
    );
    // Overhanging booth canopy roof (y = 2.76, clear above cabinet/valve & Panel 3 sightline).
    m.append(
        &Mesh::cuboid(Vec3::new(1.44, 0.10, 0.96))
            .transformed(Mat4::from_translation(
                GUN_ORIGIN + Vec3::new(-3.54, 2.78, -3.26),
            ))
            .painted(frame_steel, Look::Metal),
    );
    // Front fascia hazard stripe & glowing overhead booth work-light strip.
    m.append(
        &Mesh::cuboid(Vec3::new(1.40, 0.045, 0.03))
            .transformed(Mat4::from_translation(
                GUN_ORIGIN + Vec3::new(-3.54, 2.78, -2.29),
            ))
            .painted(hazard, Look::Plain),
    );
    m.append(
        &Mesh::cuboid(Vec3::new(1.12, 0.025, 0.07))
            .transformed(Mat4::from_translation(
                GUN_ORIGIN + Vec3::new(-3.54, 2.66, -2.72),
            ))
            .painted(canopy_glow, Look::Glow),
    );

    // Upper telemetry console bulkhead mounted behind & above Breaker Cabinet / Coolant Valve.
    m.append(
        &Mesh::cuboid(Vec3::new(1.16, 0.44, 0.14))
            .transformed(Mat4::from_translation(
                GUN_ORIGIN + Vec3::new(-3.52, 2.12, -3.20),
            ))
            .painted(console_body, Look::Metal),
    );
    // Two glowing cyan telemetry screens + one glowing amber relay load monitor.
    for &(sx, sw, col) in &[
        (-4.22f32, 0.30f32, screen_cyan),
        (-3.52, 0.34, screen_amber),
        (-2.82, 0.30, screen_cyan),
    ] {
        m.append(
            &Mesh::cuboid(Vec3::new(sw, 0.19, 0.02))
                .transformed(Mat4::from_translation(
                    GUN_ORIGIN + Vec3::new(sx, 2.22, -3.05),
                ))
                .painted(col, Look::Glow),
        );
    }
    // Row of glowing status LEDs beneath the screens.
    for i in 0..6 {
        let lx = -4.35 + i as f32 * 0.33;
        let led_col = match i % 3 {
            0 => led_green,
            1 => screen_cyan,
            _ => screen_amber,
        };
        m.append(
            &Mesh::cuboid(Vec3::new(0.038, 0.026, 0.022))
                .transformed(Mat4::from_translation(
                    GUN_ORIGIN + Vec3::new(lx, 1.86, -3.05),
                ))
                .painted(led_col, Look::Glow),
        );
    }

    // Far-west recessed diagnostic console cabinet (tucked beside Coolant Valve, z <= -2.92).
    m.append(
        &Mesh::cuboid(Vec3::new(0.22, 0.56, 0.44))
            .transformed(Mat4::from_translation(
                GUN_ORIGIN + Vec3::new(-4.46, 0.56, -3.44),
            ))
            .painted(console_body, Look::Metal),
    );
    m.append(
        &Mesh::cuboid(Vec3::new(0.16, 0.09, 0.02))
            .transformed(Mat4::from_translation(
                GUN_ORIGIN + Vec3::new(-4.46, 0.94, -2.99),
            ))
            .painted(screen_amber, Look::Glow),
    );

    m
}

/// Scattered grounded industrial yard debris (timber pallets, cable spools,
/// steel oil drums, concrete blocks) near perimeter walls, canopy columns,
/// shelving bases, and the boxcar end — never blocking walkable paths or targets.
fn gun_yard_debris() -> Mesh {
    let mut m = Mesh::default();
    let pallet_wood = [138, 102, 66];
    let spool_wood = [124, 88, 54];
    let cable_copper = [164, 96, 52];
    let drum_teal = [56, 112, 134];
    let drum_rust = [148, 74, 52];
    let drum_olive = [84, 102, 72];
    let concrete = [114, 118, 124];

    let add_pallet = |m: &mut Mesh, pos_local: Vec3, yaw: f32, stack: usize| {
        let base = GUN_ORIGIN + pos_local;
        let rot = Quat::from_rotation_y(yaw);
        for level in 0..stack {
            let y0 = level as f32 * 0.14;
            let xf = Mat4::from_rotation_translation(rot, base + Vec3::Y * y0);
            for sx in [-0.46f32, 0.0, 0.46] {
                m.append(
                    &Mesh::cuboid(Vec3::new(0.045, 0.045, 0.56))
                        .transformed(xf * Mat4::from_translation(Vec3::new(sx, 0.045, 0.0)))
                        .painted(pallet_wood, Look::Wood),
                );
            }
            for sz in [-0.42f32, -0.14, 0.14, 0.42] {
                m.append(
                    &Mesh::cuboid(Vec3::new(0.54, 0.022, 0.075))
                        .transformed(xf * Mat4::from_translation(Vec3::new(0.0, 0.112, sz)))
                        .painted(pallet_wood, Look::Wood),
                );
            }
        }
    };

    let add_drum = |m: &mut Mesh, pos_local: Vec3, col: [u8; 3]| {
        let base = GUN_ORIGIN + pos_local;
        m.append(
            &Mesh::cylinder(0.28, 0.86, 8)
                .transformed(Mat4::from_translation(base + Vec3::Y * 0.43))
                .painted(col, Look::Metal),
        );
        for ry in [0.28f32, 0.58] {
            m.append(
                &Mesh::cylinder(0.295, 0.04, 8)
                    .transformed(Mat4::from_translation(base + Vec3::Y * ry))
                    .painted(col, Look::Metal),
            );
        }
    };

    let add_cable_spool = |m: &mut Mesh, pos_local: Vec3, yaw: f32| {
        let base = GUN_ORIGIN + pos_local;
        let xf = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), base + Vec3::Y * 0.46);
        let side_rot = Quat::from_rotation_z(FRAC_PI_2);
        for sx in [-0.26f32, 0.26] {
            m.append(
                &Mesh::cylinder(0.46, 0.06, 8)
                    .transformed(xf * Mat4::from_rotation_translation(side_rot, Vec3::X * sx))
                    .painted(spool_wood, Look::Wood),
            );
        }
        m.append(
            &Mesh::cylinder(0.32, 0.46, 8)
                .transformed(xf * Mat4::from_rotation_z(FRAC_PI_2))
                .painted(cable_copper, Look::Metal),
        );
    };

    let add_concrete_block = |m: &mut Mesh, pos_local: Vec3, yaw: f32| {
        let base = GUN_ORIGIN + pos_local;
        m.append(
            &Mesh::cuboid(Vec3::new(0.52, 0.28, 0.28))
                .transformed(Mat4::from_rotation_translation(
                    Quat::from_rotation_y(yaw),
                    base + Vec3::Y * 0.28,
                ))
                .painted(concrete, Look::Wall),
        );
    };

    // West perimeter & workshop corners (strictly lx <= -9.5 or lz >= +2.6).
    add_pallet(&mut m, Vec3::new(-10.8, 0.0, 2.2), 0.14, 2);
    add_cable_spool(&mut m, Vec3::new(-10.6, 0.0, -2.0), 0.52);
    add_drum(&mut m, Vec3::new(-10.9, 0.0, -3.4), drum_rust);
    add_drum(&mut m, Vec3::new(-10.2, 0.0, -3.7), drum_teal);
    add_concrete_block(&mut m, Vec3::new(-10.4, 0.0, -6.5), 0.22);

    // North perimeter clusters along backstop wall (lz <= -18.5).
    add_pallet(&mut m, Vec3::new(-7.6, 0.0, -18.7), 0.08, 2);
    add_drum(&mut m, Vec3::new(-6.2, 0.0, -18.9), drum_olive);
    add_drum(&mut m, Vec3::new(-5.5, 0.0, -18.8), drum_rust);
    add_cable_spool(&mut m, Vec3::new(-3.8, 0.0, -18.6), -0.35);
    add_concrete_block(&mut m, Vec3::new(2.8, 0.0, -18.9), -0.10);
    add_concrete_block(&mut m, Vec3::new(4.1, 0.0, -18.8), 0.06);

    // East perimeter near workshop & south of rail bumper (clear of distant shelf at x=5.5, z=-6.5).
    add_cable_spool(&mut m, Vec3::new(10.8, 0.0, 1.8), -0.40);
    add_pallet(&mut m, Vec3::new(8.2, 0.0, 2.8), -0.18, 2);
    add_drum(&mut m, Vec3::new(8.6, 0.0, -16.8), drum_teal);
    add_drum(&mut m, Vec3::new(8.5, 0.0, -17.5), drum_olive);

    // South rear corners behind player start (z = +3.1).
    add_pallet(&mut m, Vec3::new(-7.2, 0.0, 3.1), 0.12, 1);
    add_drum(&mut m, Vec3::new(-5.8, 0.0, 3.2), drum_teal);

    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_mesh_geometry(name: &str, m: &Mesh, check_winding_vs_normal: bool) {
        assert!(!m.vertices.is_empty(), "{name}: mesh has no vertices");
        assert!(!m.indices.is_empty(), "{name}: mesh has no indices");
        assert!(
            m.indices.len().is_multiple_of(3),
            "{name}: index count {} is not a multiple of 3",
            m.indices.len()
        );

        let vcount = m.vertices.len();
        for (idx, v) in m.vertices.iter().enumerate() {
            let p = Vec3::from(v.pos);
            let n = Vec3::from(v.normal);
            assert!(
                p.is_finite(),
                "{name}: vertex {idx} has non-finite pos {p:?}"
            );
            assert!(
                n.is_finite(),
                "{name}: vertex {idx} has non-finite normal {n:?}"
            );
            let len = n.length();
            assert!(
                (len - 1.0).abs() < 1e-2,
                "{name}: vertex {idx} normal length {len} not unit ({n:?})"
            );
        }

        for (ti, tri) in m.indices.chunks(3).enumerate() {
            for &i in tri {
                assert!(
                    (i as usize) < vcount,
                    "{name}: triangle {ti} index {i} out of bounds ({vcount})"
                );
            }
            if check_winding_vs_normal {
                let v0 = Vec3::from(m.vertices[tri[0] as usize].pos);
                let v1 = Vec3::from(m.vertices[tri[1] as usize].pos);
                let v2 = Vec3::from(m.vertices[tri[2] as usize].pos);
                let face = (v1 - v0).cross(v2 - v0);
                if face.length_squared() > 1e-8 {
                    let avg_n = (Vec3::from(m.vertices[tri[0] as usize].normal)
                        + Vec3::from(m.vertices[tri[1] as usize].normal)
                        + Vec3::from(m.vertices[tri[2] as usize].normal))
                    .normalize_or(Vec3::Y);
                    assert!(
                        face.dot(avg_n) >= -1e-4,
                        "{name}: triangle {ti} winding opposes normals: face={face:?}, n={avg_n:?}"
                    );
                }
            }
        }
    }

    fn assert_heightfield_upward(name: &str, m: &Mesh) {
        assert_mesh_geometry(name, m, false);
        for (idx, v) in m.vertices.iter().enumerate() {
            assert!(
                v.normal[1] > 0.0,
                "{name}: vertex {idx} normal must face +Y, got {:?}",
                v.normal
            );
        }
        for (ti, tri) in m.indices.chunks(3).enumerate() {
            let v0 = Vec3::from(m.vertices[tri[0] as usize].pos);
            let v1 = Vec3::from(m.vertices[tri[1] as usize].pos);
            let v2 = Vec3::from(m.vertices[tri[2] as usize].pos);
            let face = (v1 - v0).cross(v2 - v0);
            assert!(
                face.y > 0.0,
                "{name}: heightfield triangle {ti} must wind CCW facing +Y, got {face:?}"
            );
        }
    }

    #[test]
    fn e1_env_meshes_valid_and_within_budget() {
        // Validate every sub-component's winding & normals cleanly.
        assert_heightfield_upward("bow_terrain_mesh", &bow_terrain_mesh());
        assert_mesh_geometry("bow_creek_mesh", &bow_creek_mesh(), true);
        assert_mesh_geometry("bow_watchtower_framing", &bow_watchtower_framing(), true);
        assert_mesh_geometry(
            "bow_foliage_and_boulders",
            &bow_foliage_and_boulders(),
            true,
        );
        assert_mesh_geometry("bow_stream_cobbles", &bow_stream_cobbles(), true);
        assert_mesh_geometry("bow_grass_tufts", &bow_grass_tufts(), true);
        assert_mesh_geometry("bow_split_rail_fences", &bow_split_rail_fences(), true);

        assert_heightfield_upward("gun_terrain_mesh", &gun_terrain_mesh());
        assert_mesh_geometry("gun_canopy_ribs", &gun_canopy_ribs(), true);
        assert_mesh_geometry("gun_floodlight_poles", &gun_floodlight_poles(), true);
        assert_mesh_geometry("gun_perimeter_barriers", &gun_perimeter_barriers(), true);
        assert_mesh_geometry("gun_towers_and_boulders", &gun_towers_and_boulders(), true);
        assert_mesh_geometry(
            "gun_perimeter_security_fences",
            &gun_perimeter_security_fences(),
            true,
        );
        assert_mesh_geometry(
            "gun_rail_spur_and_boxcar",
            &gun_rail_spur_and_boxcar(),
            true,
        );
        assert_mesh_geometry("gun_shelving_racks", &gun_shelving_racks(), true);
        assert_mesh_geometry("gun_pipes_and_cables", &gun_pipes_and_cables(), true);
        assert_mesh_geometry("gun_control_booth", &gun_control_booth(), true);
        assert_mesh_geometry("gun_yard_debris", &gun_yard_debris(), true);

        // Validate merged single-draw-call meshes & triangle budget (< 35,000).
        let bow = bow_env_mesh();
        let gun = gun_env_mesh();
        assert_mesh_geometry("bow_env_mesh", &bow, false);
        assert_mesh_geometry("gun_env_mesh", &gun, false);

        let bow_tris = bow.indices.len() / 3;
        let gun_tris = gun.indices.len() / 3;
        println!("env_mesh triangles: bow={bow_tris} gun={gun_tris}");
        assert!(
            bow_tris > 3_000 && bow_tris < MAX_ENV_TRIANGLES,
            "bow_env_mesh triangle count {bow_tris} outside (3000, {MAX_ENV_TRIANGLES})"
        );
        assert!(
            gun_tris > 3_000 && gun_tris < MAX_ENV_TRIANGLES,
            "gun_env_mesh triangle count {gun_tris} outside (3000, {MAX_ENV_TRIANGLES})"
        );

        // Determinism check: identical vertex & index counts across calls.
        let bow2 = bow_env_mesh();
        assert_eq!(bow.vertices.len(), bow2.vertices.len());
        assert_eq!(bow.indices.len(), bow2.indices.len());
        let gun2 = gun_env_mesh();
        assert_eq!(gun.vertices.len(), gun2.vertices.len());
        assert_eq!(gun.indices.len(), gun2.indices.len());

        // Per-area lighting presets check.
        let hub = light_for_area(AreaId::Hub);
        let def = Light::default();
        assert_eq!(hub.fog, def.fog);
        assert_eq!(hub.exposure, def.exposure);
        assert_eq!(hub.zenith, def.zenith);

        let ridge = light_for_area(AreaId::BeaconRidge);
        assert!((ridge.fog - 0.008).abs() < 1e-6);
        assert!((ridge.sun.length() - 1.0).abs() < 1e-5);

        let depot = light_for_area(AreaId::RelayDepot);
        assert!((depot.fog - 0.010).abs() < 1e-6);
        assert!((depot.sun.length() - 1.0).abs() < 1e-5);
    }

    #[test]
    fn s5_grass_count_and_beacon_smoke_mesh() {
        use vp_sim::FlameView;
        use vp_sim::bow_area::{BEACON_POSITIONS, BRAZIER_FIRE_POS};

        // 120+ deterministic grass tufts (each tuft emits 6 triangles).
        let grass = bow_grass_tufts();
        assert!(
            grass.indices.len() / 3 >= 120 * 6,
            "expected >= 120 grass tufts ({} tris), got {}",
            120 * 6,
            grass.indices.len() / 3
        );

        let eye = BOW_ORIGIN + Vec3::new(0.0, 1.6, 0.0);

        // Unlit beacons (only watchtower brazier burning) must produce an empty smoke mesh (0 draw calls).
        let brazier_only = [FlameView {
            pos: BRAZIER_FIRE_POS,
            radius: 0.35,
            scale: 1.0,
        }];
        let none = beacon_smoke_mesh(&brazier_only, eye, 1.5);
        assert!(
            none.indices.is_empty(),
            "brazier alone should not emit beacon smoke"
        );

        // 1 lit beacon emits 5 rising 12-sided puffs (60 triangles) with valid outward winding.
        let one_lit = [FlameView {
            pos: BEACON_POSITIONS[0] + Vec3::Y * 0.25,
            radius: 0.40,
            scale: 1.2,
        }];
        let smoke1 = beacon_smoke_mesh(&one_lit, eye, 1.25);
        assert_mesh_geometry("beacon_smoke_1", &smoke1, true);
        assert_eq!(smoke1.indices.len() / 3, 5 * 12);
        assert!(
            smoke1
                .vertices
                .iter()
                .all(|v| v.pos[1] > BEACON_POSITIONS[0].y + 0.3),
            "smoke puffs must rise above the beacon"
        );

        // All beacons lit batch into ONE mesh (5 puffs each, 12 triangles a
        // puff -> 1 draw call).
        let all_lit: Vec<FlameView> = BEACON_POSITIONS
            .iter()
            .map(|&p| FlameView {
                pos: p + Vec3::Y * 0.25,
                radius: 0.40,
                scale: 1.3,
            })
            .collect();
        let smoke3 = beacon_smoke_mesh(&all_lit, eye, 2.75);
        assert_mesh_geometry("beacon_smoke_3", &smoke3, true);
        assert_eq!(smoke3.indices.len() / 3, BEACON_POSITIONS.len() * 5 * 12);
    }
}
