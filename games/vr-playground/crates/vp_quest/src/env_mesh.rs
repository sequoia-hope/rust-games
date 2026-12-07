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
    AreaId, BOW_ORIGIN, GUN_ORIGIN, MID_RIDGE_LOCAL, depot_terrain_y, ridge_terrain_y,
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
        },
        AreaId::RelayDepot => Light {
            sun: Vec3::new(0.62, 0.36, -0.70).normalize(),
            sun_color: Vec3::new(1.85, 1.25, 0.68),
            exposure: 0.70,
            zenith: Vec3::new(0.10, 0.20, 0.28),
            horizon: Vec3::new(0.76, 0.48, 0.24),
            fog: 0.010,
            ground: Vec3::new(0.14, 0.15, 0.17),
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
/// against walkable `Surface::Floor` decks (watchtower, mid-ridge, summit).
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

    // Keep terrain cleanly below the summit deck (top y = 2.0, bottom y = 1.90)
    // across its footprint with a gentle blend outward.
    let sx = ((lx.abs() - 5.2) / 3.0).clamp(0.0, 1.0);
    let sz = (((lz + 30.0).abs() - 4.7) / 3.0).clamp(0.0, 1.0);
    let summit_out = sx.max(sz);
    if summit_out < 1.0 {
        let blend = smoothstep(0.0, 1.0, summit_out as f64) as f32;
        let deck_under = 1.86;
        y = y.min(deck_under * (1.0 - blend) + y * blend);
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
            BOW_ORIGIN + Vec3::new(0.0, 2.55, -31.5),
            8.0,
            [255.0, 146.0, 58.0],
            0.68,
        ),
    ];

    build_heightfield(
        HeightfieldGrid {
            nx: 40,
            nz: 36,
            x_min: BOW_ORIGIN.x - 44.0,
            x_max: BOW_ORIGIN.x + 44.0,
            z_min: BOW_ORIGIN.z - 50.0,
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

            // Creek bed transition below y = -0.15.
            if y < -0.10 {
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
    // clearing, zipline flight corridor, and summit deck.
    let near_watchtower = lx.abs() < 6.8 && (-6.6..=6.0).contains(&lz);
    let near_mid_ridge = (lx - MID_RIDGE_LOCAL.x).abs() < 8.0 && (-22.5..=-7.5).contains(&lz);
    let near_summit = lx.abs() < 7.2 && (-36.5..=-23.5).contains(&lz);
    let central_sightline = lx.abs() < 4.5 && (-35.0..=2.0).contains(&lz);
    near_watchtower || near_mid_ridge || near_summit || central_sightline
}

/// Places ~28 deterministic low-poly pine trees and ~22 angular alpine boulders
/// outside the walkable pads around Beacon Ridge.
fn bow_foliage_and_boulders() -> Mesh {
    let mut m = Mesh::default();
    let mut rng = Mulberry32::new(0xB3AC_2026);

    // 28 low-poly alpine pine trees distributed around the valley flanks & ridges.
    let mut placed_trees = Vec::with_capacity(28);
    let mut attempts = 0;
    while placed_trees.len() < 28 && attempts < 800 {
        attempts += 1;
        let lx = rand_range(&mut rng, -36.0, 36.0);
        let lz = rand_range(&mut rng, -42.0, 16.0);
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
        let lz = rand_range(&mut rng, -40.0, 14.0);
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

// ---------------------------------------------------------------------------
// Relay Depot (gun_env_mesh)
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

    // East & West courtyard edges (x = +/-12.55).
    for sx in [-12.55f32, 12.55] {
        for &sz in &[-17.8f32, -13.2, -8.6, -4.0, 0.6] {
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

        assert_heightfield_upward("gun_terrain_mesh", &gun_terrain_mesh());
        assert_mesh_geometry("gun_canopy_ribs", &gun_canopy_ribs(), true);
        assert_mesh_geometry("gun_floodlight_poles", &gun_floodlight_poles(), true);
        assert_mesh_geometry("gun_perimeter_barriers", &gun_perimeter_barriers(), true);
        assert_mesh_geometry("gun_towers_and_boulders", &gun_towers_and_boulders(), true);

        // Validate merged single-draw-call meshes & triangle budget (< 35,000).
        let bow = bow_env_mesh();
        let gun = gun_env_mesh();
        assert_mesh_geometry("bow_env_mesh", &bow, false);
        assert_mesh_geometry("gun_env_mesh", &gun, false);

        let bow_tris = bow.indices.len() / 3;
        let gun_tris = gun.indices.len() / 3;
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
}
