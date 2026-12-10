//! Procedural 3D vector-quad text and VR UI panels.
//!
//! Renders printable ASCII (`32..=126`) directly into [`Mesh`] triangles using
//! rectangular stroke quads in the local XY plane facing `+Z` (`z = 0.004`).
//! Text uses [`Look::Glow`] so it remains crisp and legible against dark
//! [`Look::Plain`] backing panels under any lighting condition.

use glam::{Mat4, Vec2, Vec3};

use crate::mesh::{Look, Mesh, Vertex};

/// Default cap height (metres) for dialogue, objective, and score panels.
/// At 1.5–2.8 m reading distance this gives 2.5–4.67 cm per metre
/// (comfortably above the 2.5 cm/m VR legibility floor).
pub const DEFAULT_CAP_HEIGHT: f32 = 0.070;

/// Local Z offset where text quads sit in front of a panel's face (`z = 0`).
pub const TEXT_Z: f32 = 0.004;

/// Horizontal character advance as a multiple of `cap_height`.
const CHAR_ADVANCE: f32 = 0.68;

/// Visual glyph width (excluding inter-character gap) as a multiple of `cap_height`.
const GLYPH_WIDTH: f32 = 0.54;

/// Line-to-line vertical spacing as a multiple of `cap_height`.
pub const LINE_HEIGHT: f32 = 1.45;

/// Stroke thickness as a multiple of `cap_height`.
const STROKE_THICKNESS: f32 = 0.13;

/// Visual specification for a 3D VR panel (dialogue, objectives, or score).
#[derive(Clone, Copy, Debug)]
pub struct PanelSpec<'a> {
    pub title: &'a str,
    pub body: &'a str,
    pub footer: &'a str,
    pub width: f32,
    pub height: f32,
    pub cap_height: f32,
    pub accent: [u8; 3],
    pub bg: [u8; 3],
}

/// Angular legibility metric: cap height per metre of reading distance.
/// VR panels should target `>= 0.025` (2.5 cm per metre of distance).
pub fn cap_height_per_meter(cap_height: f32, distance_m: f32) -> f32 {
    if distance_m > 0.0 {
        cap_height / distance_m
    } else {
        0.0
    }
}

/// Word-wraps `text` into lines of at most `max_cols` characters.
/// Explicit `\n` breaks are preserved, and words longer than `max_cols` are
/// split cleanly across lines.
pub fn word_wrap(text: &str, max_cols: usize) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    let cols = max_cols.max(1);
    let mut lines = Vec::new();
    for raw_line in text.split('\n') {
        if raw_line.trim().is_empty() {
            lines.push(String::new());
            continue;
        }
        let mut current = String::new();
        for word in raw_line.split_whitespace() {
            let wlen = word.chars().count();
            if current.is_empty() {
                if wlen <= cols {
                    current.push_str(word);
                } else {
                    push_split_word(word, cols, &mut current, &mut lines);
                }
            } else if current.chars().count() + 1 + wlen <= cols {
                current.push(' ');
                current.push_str(word);
            } else {
                lines.push(std::mem::take(&mut current));
                if wlen <= cols {
                    current.push_str(word);
                } else {
                    push_split_word(word, cols, &mut current, &mut lines);
                }
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
    }
    lines
}

fn push_split_word(word: &str, cols: usize, current: &mut String, lines: &mut Vec<String>) {
    let mut chunk = String::new();
    let mut count = 0;
    for ch in word.chars() {
        chunk.push(ch);
        count += 1;
        if count == cols {
            lines.push(std::mem::take(&mut chunk));
            count = 0;
        }
    }
    if !chunk.is_empty() {
        *current = chunk;
    }
}

/// Builds a [`Mesh`] for `text` in the local XY plane facing `+Z` at `z = 0.004`.
///
/// The text block is word-wrapped to fit `max_width` (when `max_width > 0.0`)
/// and centered around `(0.0, 0.0)` in X and Y.
pub fn build_text_mesh(text: &str, cap_height: f32, max_width: f32, color: [u8; 3]) -> Mesh {
    if text.is_empty() || cap_height <= 0.0 {
        return Mesh::default();
    }
    let advance = cap_height * CHAR_ADVANCE;
    let max_cols = if max_width > 0.0 {
        (max_width / advance).floor().max(1.0) as usize
    } else {
        usize::MAX
    };
    let lines = word_wrap(text, max_cols);
    if lines.is_empty() {
        return Mesh::default();
    }
    let line_step = cap_height * LINE_HEIGHT;
    let max_line_chars = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
    let block_w = if max_line_chars > 0 {
        (max_line_chars - 1) as f32 * advance + cap_height * GLYPH_WIDTH
    } else {
        0.0
    };
    let block_h = (lines.len() - 1) as f32 * line_step + cap_height;
    let origin_x = -0.5 * block_w;
    let top_y = 0.5 * block_h;
    build_text_block(&lines, cap_height, origin_x, top_y, TEXT_Z, color)
}

/// Whether a panel shows all of its text: the title on one line and every
/// line of the wrapped body (the mesh drops what does not fit).
pub fn fits(spec: &PanelSpec<'_>) -> bool {
    let w = spec.width.max(0.2);
    let h = spec.height.max(0.15);
    let cap = spec.cap_height.max(0.01);
    let pad = (w * 0.05).clamp(0.03, 0.08);
    let inner_w = (w - 2.0 * pad).max(cap);
    let title_cap = (cap * 1.2).min(h * 0.22);
    let has_title = !spec.title.trim().is_empty();
    let header_h = if has_title {
        (title_cap * 1.65).min(h * 0.34)
    } else {
        (h * 0.08).clamp(0.02, 0.045)
    };
    let title_cols = (inner_w / (title_cap * CHAR_ADVANCE)).floor().max(1.0) as usize;
    if word_wrap(spec.title, title_cols).len() > 1 {
        return false;
    }
    let footer_cap = (cap * 0.82).max(0.02);
    let footer_band_h = if spec.footer.trim().is_empty() {
        0.0
    } else {
        footer_cap * 1.7
    };
    let footer_cols = (inner_w / (footer_cap * CHAR_ADVANCE)).floor().max(1.0) as usize;
    if word_wrap(spec.footer, footer_cols).len() > 1 {
        return false;
    }
    let body_top_y = 0.5 * h - header_h - pad * 0.75;
    let body_bottom_limit = -0.5 * h + pad * 0.7 + footer_band_h;
    let avail_h = (body_top_y - body_bottom_limit).max(cap);
    let max_lines = (((avail_h - cap) / (cap * LINE_HEIGHT)).floor().max(0.0) as usize) + 1;
    let body_cols = (inner_w / (cap * CHAR_ADVANCE)).floor().max(1.0) as usize;
    word_wrap(spec.body, body_cols).len() <= max_lines
}

/// The middle of body line `row` (counted from 0, each body line one row of
/// text, no wrapping) on the panel's face, in the panel's frame: the same
/// layout as [`build_panel_mesh`], for pointing at a line (a menu's items).
pub fn body_line_center_y(spec: &PanelSpec<'_>, row: usize) -> f32 {
    let w = spec.width.max(0.2);
    let h = spec.height.max(0.15);
    let cap = spec.cap_height.max(0.01);
    let pad = (w * 0.05).clamp(0.03, 0.08);
    let title_cap = (cap * 1.2).min(h * 0.22);
    let header_h = if spec.title.trim().is_empty() {
        (h * 0.08).clamp(0.02, 0.045)
    } else {
        (title_cap * 1.65).min(h * 0.34)
    };
    let body_top_y = 0.5 * h - header_h - pad * 0.75;
    body_top_y - 0.5 * cap - row as f32 * cap * LINE_HEIGHT
}

/// The height of one body line, m.
pub fn body_line_step(spec: &PanelSpec<'_>) -> f32 {
    spec.cap_height.max(0.01) * LINE_HEIGHT
}

/// Builds a complete 3D VR UI panel centered at `(0, 0, 0)` facing `+Z`:
/// dark backing slab, colored accent header bar, rendered title, word-wrapped
/// body text at `spec.cap_height`, and an optional footer line.
pub fn build_panel_mesh(spec: &PanelSpec<'_>) -> Mesh {
    let w = spec.width.max(0.2);
    let h = spec.height.max(0.15);
    let cap = spec.cap_height.max(0.01);
    let pad = (w * 0.05).clamp(0.03, 0.08);
    let inner_w = (w - 2.0 * pad).max(cap);

    let mut mesh = Mesh::default();

    // Backing board: solid thin slab with front face at z = 0.0.
    let board_depth = 0.018;
    mesh.append(
        &Mesh::cuboid(Vec3::new(0.5 * w, 0.5 * h, 0.5 * board_depth))
            .transformed(Mat4::from_translation(Vec3::new(
                0.0,
                0.0,
                -0.5 * board_depth,
            )))
            .painted(spec.bg, Look::Plain),
    );

    // Subtle dark outer frame border around the front perimeter.
    let frame_col = [
        spec.bg[0].saturating_add(18),
        spec.bg[1].saturating_add(20),
        spec.bg[2].saturating_add(26),
    ];
    let border = 0.012;
    let frame_z = 0.001;
    // Bottom, left, right trim bars (top is covered by the accent header).
    push_front_quad(
        &mut mesh,
        Vec2::new(-0.5 * w, -0.5 * h),
        Vec2::new(0.5 * w, -0.5 * h + border),
        frame_z,
        frame_col,
        Look::Plain,
    );
    push_front_quad(
        &mut mesh,
        Vec2::new(-0.5 * w, -0.5 * h),
        Vec2::new(-0.5 * w + border, 0.5 * h),
        frame_z,
        frame_col,
        Look::Plain,
    );
    push_front_quad(
        &mut mesh,
        Vec2::new(0.5 * w - border, -0.5 * h),
        Vec2::new(0.5 * w, 0.5 * h),
        frame_z,
        frame_col,
        Look::Plain,
    );

    // Colored accent header bar at top.
    let has_title = !spec.title.trim().is_empty();
    let title_cap = (cap * 1.2).min(h * 0.22);
    let header_h = if has_title {
        (title_cap * 1.65).min(h * 0.34)
    } else {
        (h * 0.08).clamp(0.02, 0.045)
    };
    let header_bottom = 0.5 * h - header_h;
    mesh.append(
        &Mesh::cuboid(Vec3::new(0.5 * w, 0.5 * header_h, 0.001))
            .transformed(Mat4::from_translation(Vec3::new(
                0.0,
                header_bottom + 0.5 * header_h,
                0.001,
            )))
            .painted(spec.accent, Look::Plain),
    );

    // Crisp glowing accent divider line beneath the header.
    let accent_glow = brighten(spec.accent, 0.35);
    push_front_quad(
        &mut mesh,
        Vec2::new(-0.5 * w, header_bottom - 0.006),
        Vec2::new(0.5 * w, header_bottom),
        0.0025,
        accent_glow,
        Look::Glow,
    );

    // Title text inside the header bar.
    if has_title {
        let title_cols = (inner_w / (title_cap * CHAR_ADVANCE)).floor().max(1.0) as usize;
        let title_lines = word_wrap(spec.title, title_cols);
        if let Some(first) = title_lines.first() {
            let title_top_y = header_bottom + 0.5 * (header_h + title_cap);
            mesh.append(&build_text_block(
                std::slice::from_ref(first),
                title_cap,
                -0.5 * w + pad,
                title_top_y,
                TEXT_Z,
                [248, 250, 255],
            ));
        }
    }

    // Optional footer strip near the bottom of the panel.
    let has_footer = !spec.footer.trim().is_empty();
    let footer_cap = (cap * 0.82).max(0.02);
    let footer_band_h = if has_footer { footer_cap * 1.7 } else { 0.0 };
    let body_bottom_limit = -0.5 * h + pad * 0.7 + footer_band_h;

    if has_footer {
        let div_y = -0.5 * h + footer_band_h;
        push_front_quad(
            &mut mesh,
            Vec2::new(-0.5 * w + pad, div_y - 0.003),
            Vec2::new(0.5 * w - pad, div_y),
            0.0025,
            frame_col,
            Look::Plain,
        );
        let footer_cols = (inner_w / (footer_cap * CHAR_ADVANCE)).floor().max(1.0) as usize;
        let footer_lines = word_wrap(spec.footer, footer_cols);
        if let Some(first) = footer_lines.first() {
            let footer_top_y = -0.5 * h + 0.5 * (footer_band_h + footer_cap);
            mesh.append(&build_text_block(
                std::slice::from_ref(first),
                footer_cap,
                -0.5 * w + pad,
                footer_top_y,
                TEXT_Z,
                brighten(spec.accent, 0.55),
            ));
        }
    }

    // Word-wrapped body text.
    if !spec.body.trim().is_empty() {
        let body_cols = (inner_w / (cap * CHAR_ADVANCE)).floor().max(1.0) as usize;
        let mut body_lines = word_wrap(spec.body, body_cols);
        let body_top_y = header_bottom - pad * 0.75;
        let avail_h = (body_top_y - body_bottom_limit).max(cap);
        let line_step = cap * LINE_HEIGHT;
        let max_lines = (((avail_h - cap) / line_step).floor().max(0.0) as usize) + 1;
        body_lines.truncate(max_lines);
        mesh.append(&build_text_block(
            &body_lines,
            cap,
            -0.5 * w + pad,
            body_top_y,
            TEXT_Z,
            [236, 242, 250],
        ));
    }

    mesh
}

fn brighten(rgb: [u8; 3], amount: f32) -> [u8; 3] {
    let t = amount.clamp(0.0, 1.0);
    rgb.map(|c| {
        (c as f32 + (255.0 - c as f32) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    })
}

fn push_front_quad(
    mesh: &mut Mesh,
    min_xy: Vec2,
    max_xy: Vec2,
    z: f32,
    color: [u8; 3],
    look: Look,
) {
    let rgba = [color[0], color[1], color[2], look as u8];
    let n = [0.0, 0.0, 1.0];
    let base = mesh.vertices.len() as u32;
    for p in [
        [min_xy.x, min_xy.y, z],
        [max_xy.x, min_xy.y, z],
        [max_xy.x, max_xy.y, z],
        [min_xy.x, max_xy.y, z],
    ] {
        mesh.vertices.push(Vertex {
            pos: p,
            normal: n,
            color: rgba,
        });
    }
    mesh.indices
        .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
}

fn build_text_block(
    lines: &[String],
    cap_height: f32,
    origin_x: f32,
    top_y: f32,
    z: f32,
    color: [u8; 3],
) -> Mesh {
    let mut mesh = Mesh::default();
    let advance = cap_height * CHAR_ADVANCE;
    let line_step = cap_height * LINE_HEIGHT;
    let half_stroke = 0.5 * cap_height * STROKE_THICKNESS;
    let glyph_w = cap_height * GLYPH_WIDTH;
    let rgba = [color[0], color[1], color[2], Look::Glow as u8];

    for (row, line) in lines.iter().enumerate() {
        let baseline_y = top_y - cap_height - row as f32 * line_step;
        for (col, ch) in line.chars().enumerate() {
            let x0 = origin_x + col as f32 * advance;
            emit_glyph(
                &mut mesh,
                ch,
                x0,
                baseline_y,
                z,
                glyph_w,
                cap_height,
                half_stroke,
                rgba,
            );
        }
    }
    mesh
}

#[allow(clippy::too_many_arguments)]
fn emit_glyph(
    mesh: &mut Mesh,
    ch: char,
    x0: f32,
    baseline_y: f32,
    z: f32,
    glyph_w: f32,
    cap_height: f32,
    half_stroke: f32,
    rgba: [u8; 4],
) {
    let strokes = glyph_strokes(ch);
    if strokes.is_empty() {
        return;
    }
    let usable_w = (glyph_w - 2.0 * half_stroke).max(half_stroke);
    let usable_h = (cap_height - 2.0 * half_stroke).max(half_stroke);
    let map = |gx: i8, gy: i8| -> Vec2 {
        Vec2::new(
            x0 + half_stroke + (gx as f32 / 4.0) * usable_w,
            baseline_y + half_stroke + (gy as f32 / 6.0) * usable_h,
        )
    };

    for &(ax, ay, bx, by) in strokes {
        let a = map(ax, ay);
        let b = map(bx, by);
        emit_stroke_quad(mesh, a, b, z, half_stroke, rgba);
    }
}

fn emit_stroke_quad(mesh: &mut Mesh, a: Vec2, b: Vec2, z: f32, half_w: f32, rgba: [u8; 4]) {
    let delta = b - a;
    let len = delta.length();
    let corners = if len < 1e-6 {
        let r = half_w * 1.15;
        [
            Vec2::new(a.x - r, a.y - r),
            Vec2::new(a.x + r, a.y - r),
            Vec2::new(a.x + r, a.y + r),
            Vec2::new(a.x - r, a.y + r),
        ]
    } else {
        let dir = delta / len;
        let perp = Vec2::new(-dir.y, dir.x) * half_w;
        // Extend ends slightly so adjacent strokes join cleanly without corner notches.
        let ext = dir * (half_w * 0.72);
        let p0 = a - ext;
        let p1 = b + ext;
        [p0 - perp, p1 - perp, p1 + perp, p0 + perp]
    };

    let base = mesh.vertices.len() as u32;
    let n = [0.0, 0.0, 1.0];
    for c in corners {
        mesh.vertices.push(Vertex {
            pos: [c.x, c.y, z],
            normal: n,
            color: rgba,
        });
    }
    // CCW in XY plane => face normal = +Z.
    mesh.indices
        .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
}

/// Vector stroke segments `(x0, y0, x1, y1)` on an integer `4 x 6` grid
/// (`x: 0..=4`, `y: 0..=6` with descenders down to `-2`) for printable ASCII
/// `32..=126`.
fn glyph_strokes(ch: char) -> &'static [(i8, i8, i8, i8)] {
    match ch {
        ' ' => &[],
        '!' => &[(2, 6, 2, 2), (2, 0, 2, 0)],
        '"' => &[(1, 6, 1, 4), (3, 6, 3, 4)],
        '#' => &[(1, 6, 1, 0), (3, 6, 3, 0), (0, 4, 4, 4), (0, 2, 4, 2)],
        '$' => &[
            (2, 6, 2, 0),
            (4, 5, 1, 5),
            (1, 5, 0, 4),
            (0, 4, 1, 3),
            (1, 3, 3, 3),
            (3, 3, 4, 2),
            (4, 2, 3, 1),
            (3, 1, 0, 1),
        ],
        '%' => &[(0, 0, 4, 6), (0, 5, 0, 5), (4, 1, 4, 1)],
        '&' => &[
            (4, 0, 1, 4),
            (1, 4, 1, 5),
            (1, 5, 2, 6),
            (2, 6, 3, 5),
            (3, 5, 3, 4),
            (3, 4, 0, 2),
            (0, 2, 0, 1),
            (0, 1, 1, 0),
            (1, 0, 2, 0),
            (2, 0, 4, 2),
        ],
        '\'' => &[(2, 6, 2, 4)],
        '(' => &[(3, 6, 1, 4), (1, 4, 1, 2), (1, 2, 3, 0)],
        ')' => &[(1, 6, 3, 4), (3, 4, 3, 2), (3, 2, 1, 0)],
        '*' => &[(2, 5, 2, 1), (0, 4, 4, 2), (0, 2, 4, 4)],
        '+' => &[(2, 5, 2, 1), (0, 3, 4, 3)],
        ',' => &[(2, 1, 2, 0), (2, 0, 1, -1)],
        '-' => &[(0, 3, 4, 3)],
        '.' => &[(2, 0, 2, 0)],
        '/' => &[(0, 0, 4, 6)],
        '0' => &[
            (1, 6, 3, 6),
            (3, 6, 4, 5),
            (4, 5, 4, 1),
            (4, 1, 3, 0),
            (3, 0, 1, 0),
            (1, 0, 0, 1),
            (0, 1, 0, 5),
            (0, 5, 1, 6),
            (1, 1, 3, 5),
        ],
        '1' => &[(1, 5, 2, 6), (2, 6, 2, 0), (1, 0, 3, 0)],
        '2' => &[
            (0, 5, 1, 6),
            (1, 6, 3, 6),
            (3, 6, 4, 5),
            (4, 5, 4, 4),
            (4, 4, 0, 0),
            (0, 0, 4, 0),
        ],
        '3' => &[
            (0, 5, 1, 6),
            (1, 6, 3, 6),
            (3, 6, 4, 5),
            (4, 5, 4, 4),
            (4, 4, 3, 3),
            (2, 3, 3, 3),
            (3, 3, 4, 2),
            (4, 2, 4, 1),
            (4, 1, 3, 0),
            (3, 0, 1, 0),
            (1, 0, 0, 1),
        ],
        '4' => &[(3, 0, 3, 6), (3, 6, 0, 2), (0, 2, 4, 2)],
        '5' => &[
            (4, 6, 0, 6),
            (0, 6, 0, 3),
            (0, 3, 3, 3),
            (3, 3, 4, 2),
            (4, 2, 4, 1),
            (4, 1, 3, 0),
            (3, 0, 1, 0),
            (1, 0, 0, 1),
        ],
        '6' => &[
            (3, 6, 1, 6),
            (1, 6, 0, 5),
            (0, 5, 0, 1),
            (0, 1, 1, 0),
            (1, 0, 3, 0),
            (3, 0, 4, 1),
            (4, 1, 4, 2),
            (4, 2, 3, 3),
            (3, 3, 0, 3),
        ],
        '7' => &[(0, 6, 4, 6), (4, 6, 1, 0)],
        '8' => &[
            (1, 6, 3, 6),
            (3, 6, 4, 5),
            (4, 5, 4, 4),
            (4, 4, 3, 3),
            (3, 3, 1, 3),
            (1, 3, 0, 4),
            (0, 4, 0, 5),
            (0, 5, 1, 6),
            (1, 3, 0, 2),
            (0, 2, 0, 1),
            (0, 1, 1, 0),
            (1, 0, 3, 0),
            (3, 0, 4, 1),
            (4, 1, 4, 2),
            (4, 2, 3, 3),
        ],
        '9' => &[
            (1, 0, 3, 0),
            (3, 0, 4, 1),
            (4, 1, 4, 5),
            (4, 5, 3, 6),
            (3, 6, 1, 6),
            (1, 6, 0, 5),
            (0, 5, 0, 4),
            (0, 4, 1, 3),
            (1, 3, 4, 3),
        ],
        ':' => &[(2, 4, 2, 4), (2, 1, 2, 1)],
        ';' => &[(2, 4, 2, 4), (2, 1, 2, 0), (2, 0, 1, -1)],
        '<' => &[(4, 5, 0, 3), (0, 3, 4, 1)],
        '=' => &[(0, 4, 4, 4), (0, 2, 4, 2)],
        '>' => &[(0, 5, 4, 3), (4, 3, 0, 1)],
        '?' => &[
            (0, 5, 1, 6),
            (1, 6, 3, 6),
            (3, 6, 4, 5),
            (4, 5, 4, 4),
            (4, 4, 2, 3),
            (2, 3, 2, 2),
            (2, 0, 2, 0),
        ],
        '@' => &[
            (3, 0, 1, 0),
            (1, 0, 0, 1),
            (0, 1, 0, 5),
            (0, 5, 1, 6),
            (1, 6, 3, 6),
            (3, 6, 4, 5),
            (4, 5, 4, 2),
            (4, 2, 2, 2),
            (2, 2, 1, 3),
            (1, 3, 2, 4),
            (2, 4, 3, 4),
            (3, 4, 3, 2),
        ],
        'A' => &[(0, 0, 2, 6), (2, 6, 4, 0), (1, 2, 3, 2)],
        'B' => &[
            (0, 0, 0, 6),
            (0, 6, 3, 6),
            (3, 6, 4, 5),
            (4, 5, 4, 4),
            (4, 4, 3, 3),
            (0, 3, 3, 3),
            (3, 3, 4, 2),
            (4, 2, 4, 1),
            (4, 1, 3, 0),
            (3, 0, 0, 0),
        ],
        'C' => &[
            (4, 5, 3, 6),
            (3, 6, 1, 6),
            (1, 6, 0, 5),
            (0, 5, 0, 1),
            (0, 1, 1, 0),
            (1, 0, 3, 0),
            (3, 0, 4, 1),
        ],
        'D' => &[
            (0, 0, 0, 6),
            (0, 6, 2, 6),
            (2, 6, 4, 4),
            (4, 4, 4, 2),
            (4, 2, 2, 0),
            (2, 0, 0, 0),
        ],
        'E' => &[(0, 0, 0, 6), (0, 6, 4, 6), (0, 3, 3, 3), (0, 0, 4, 0)],
        'F' => &[(0, 0, 0, 6), (0, 6, 4, 6), (0, 3, 3, 3)],
        'G' => &[
            (4, 5, 3, 6),
            (3, 6, 1, 6),
            (1, 6, 0, 5),
            (0, 5, 0, 1),
            (0, 1, 1, 0),
            (1, 0, 3, 0),
            (3, 0, 4, 1),
            (4, 1, 4, 3),
            (4, 3, 2, 3),
        ],
        'H' => &[(0, 0, 0, 6), (4, 0, 4, 6), (0, 3, 4, 3)],
        'I' => &[(1, 6, 3, 6), (2, 6, 2, 0), (1, 0, 3, 0)],
        'J' => &[
            (1, 6, 4, 6),
            (3, 6, 3, 1),
            (3, 1, 2, 0),
            (2, 0, 1, 0),
            (1, 0, 0, 1),
        ],
        'K' => &[(0, 0, 0, 6), (4, 6, 0, 3), (1, 4, 4, 0)],
        'L' => &[(0, 6, 0, 0), (0, 0, 4, 0)],
        'M' => &[(0, 0, 0, 6), (0, 6, 2, 3), (2, 3, 4, 6), (4, 6, 4, 0)],
        'N' => &[(0, 0, 0, 6), (0, 6, 4, 0), (4, 0, 4, 6)],
        'O' => &[
            (1, 6, 3, 6),
            (3, 6, 4, 5),
            (4, 5, 4, 1),
            (4, 1, 3, 0),
            (3, 0, 1, 0),
            (1, 0, 0, 1),
            (0, 1, 0, 5),
            (0, 5, 1, 6),
        ],
        'P' => &[
            (0, 0, 0, 6),
            (0, 6, 3, 6),
            (3, 6, 4, 5),
            (4, 5, 4, 4),
            (4, 4, 3, 3),
            (3, 3, 0, 3),
        ],
        'Q' => &[
            (1, 6, 3, 6),
            (3, 6, 4, 5),
            (4, 5, 4, 1),
            (4, 1, 3, 0),
            (3, 0, 1, 0),
            (1, 0, 0, 1),
            (0, 1, 0, 5),
            (0, 5, 1, 6),
            (2, 2, 4, 0),
        ],
        'R' => &[
            (0, 0, 0, 6),
            (0, 6, 3, 6),
            (3, 6, 4, 5),
            (4, 5, 4, 4),
            (4, 4, 3, 3),
            (3, 3, 0, 3),
            (2, 3, 4, 0),
        ],
        'S' => &[
            (4, 5, 3, 6),
            (3, 6, 1, 6),
            (1, 6, 0, 5),
            (0, 5, 0, 4),
            (0, 4, 1, 3),
            (1, 3, 3, 3),
            (3, 3, 4, 2),
            (4, 2, 4, 1),
            (4, 1, 3, 0),
            (3, 0, 1, 0),
            (1, 0, 0, 1),
        ],
        'T' => &[(0, 6, 4, 6), (2, 6, 2, 0)],
        'U' => &[
            (0, 6, 0, 1),
            (0, 1, 1, 0),
            (1, 0, 3, 0),
            (3, 0, 4, 1),
            (4, 1, 4, 6),
        ],
        'V' => &[(0, 6, 2, 0), (2, 0, 4, 6)],
        'W' => &[(0, 6, 1, 0), (1, 0, 2, 3), (2, 3, 3, 0), (3, 0, 4, 6)],
        'X' => &[(0, 6, 4, 0), (0, 0, 4, 6)],
        'Y' => &[(0, 6, 2, 3), (4, 6, 2, 3), (2, 3, 2, 0)],
        'Z' => &[(0, 6, 4, 6), (4, 6, 0, 0), (0, 0, 4, 0)],
        '[' => &[(3, 6, 1, 6), (1, 6, 1, 0), (1, 0, 3, 0)],
        '\\' => &[(0, 6, 4, 0)],
        ']' => &[(1, 6, 3, 6), (3, 6, 3, 0), (3, 0, 1, 0)],
        '^' => &[(0, 4, 2, 6), (2, 6, 4, 4)],
        '_' => &[(0, 0, 4, 0)],
        '`' => &[(1, 6, 3, 5)],
        'a' => &[
            (1, 4, 3, 4),
            (3, 4, 4, 3),
            (4, 3, 4, 0),
            (4, 2, 1, 2),
            (1, 2, 0, 1),
            (0, 1, 1, 0),
            (1, 0, 3, 0),
            (3, 0, 4, 1),
        ],
        'b' => &[
            (0, 6, 0, 0),
            (0, 3, 1, 4),
            (1, 4, 3, 4),
            (3, 4, 4, 3),
            (4, 3, 4, 1),
            (4, 1, 3, 0),
            (3, 0, 1, 0),
            (1, 0, 0, 1),
        ],
        'c' => &[
            (4, 3, 3, 4),
            (3, 4, 1, 4),
            (1, 4, 0, 3),
            (0, 3, 0, 1),
            (0, 1, 1, 0),
            (1, 0, 3, 0),
            (3, 0, 4, 1),
        ],
        'd' => &[
            (4, 6, 4, 0),
            (4, 3, 3, 4),
            (3, 4, 1, 4),
            (1, 4, 0, 3),
            (0, 3, 0, 1),
            (0, 1, 1, 0),
            (1, 0, 3, 0),
            (3, 0, 4, 1),
        ],
        'e' => &[
            (0, 2, 4, 2),
            (4, 2, 4, 3),
            (4, 3, 3, 4),
            (3, 4, 1, 4),
            (1, 4, 0, 3),
            (0, 3, 0, 1),
            (0, 1, 1, 0),
            (1, 0, 3, 0),
            (3, 0, 4, 1),
        ],
        'f' => &[(4, 6, 2, 6), (2, 6, 1, 5), (1, 5, 1, 0), (0, 3, 3, 3)],
        'g' => &[
            (4, 4, 4, -1),
            (4, -1, 3, -2),
            (3, -2, 1, -2),
            (4, 3, 3, 4),
            (3, 4, 1, 4),
            (1, 4, 0, 3),
            (0, 3, 0, 1),
            (0, 1, 1, 0),
            (1, 0, 3, 0),
            (3, 0, 4, 1),
        ],
        'h' => &[
            (0, 6, 0, 0),
            (0, 3, 1, 4),
            (1, 4, 3, 4),
            (3, 4, 4, 3),
            (4, 3, 4, 0),
        ],
        'i' => &[(2, 6, 2, 6), (2, 4, 2, 0), (1, 0, 3, 0)],
        'j' => &[(3, 6, 3, 6), (3, 4, 3, -1), (3, -1, 2, -2), (2, -2, 1, -2)],
        'k' => &[(0, 6, 0, 0), (4, 4, 0, 2), (1, 2, 4, 0)],
        'l' => &[(2, 6, 2, 1), (2, 1, 3, 0)],
        'm' => &[
            (0, 0, 0, 4),
            (0, 3, 1, 4),
            (1, 4, 2, 3),
            (2, 3, 2, 0),
            (2, 3, 3, 4),
            (3, 4, 4, 3),
            (4, 3, 4, 0),
        ],
        'n' => &[
            (0, 0, 0, 4),
            (0, 3, 1, 4),
            (1, 4, 3, 4),
            (3, 4, 4, 3),
            (4, 3, 4, 0),
        ],
        'o' => &[
            (1, 4, 3, 4),
            (3, 4, 4, 3),
            (4, 3, 4, 1),
            (4, 1, 3, 0),
            (3, 0, 1, 0),
            (1, 0, 0, 1),
            (0, 1, 0, 3),
            (0, 3, 1, 4),
        ],
        'p' => &[
            (0, 4, 0, -2),
            (0, 3, 1, 4),
            (1, 4, 3, 4),
            (3, 4, 4, 3),
            (4, 3, 4, 1),
            (4, 1, 3, 0),
            (3, 0, 1, 0),
            (1, 0, 0, 1),
        ],
        'q' => &[
            (4, 4, 4, -2),
            (4, 3, 3, 4),
            (3, 4, 1, 4),
            (1, 4, 0, 3),
            (0, 3, 0, 1),
            (0, 1, 1, 0),
            (1, 0, 3, 0),
            (3, 0, 4, 1),
        ],
        'r' => &[(0, 0, 0, 4), (0, 3, 1, 4), (1, 4, 3, 4), (3, 4, 4, 3)],
        's' => &[
            (4, 4, 1, 4),
            (1, 4, 0, 3),
            (0, 3, 1, 2),
            (1, 2, 3, 2),
            (3, 2, 4, 1),
            (4, 1, 3, 0),
            (3, 0, 0, 0),
        ],
        't' => &[(2, 6, 2, 1), (2, 1, 3, 0), (0, 4, 4, 4)],
        'u' => &[
            (0, 4, 0, 1),
            (0, 1, 1, 0),
            (1, 0, 3, 0),
            (3, 0, 4, 1),
            (4, 4, 4, 0),
        ],
        'v' => &[(0, 4, 2, 0), (2, 0, 4, 4)],
        'w' => &[(0, 4, 1, 0), (1, 0, 2, 2), (2, 2, 3, 0), (3, 0, 4, 4)],
        'x' => &[(0, 4, 4, 0), (0, 0, 4, 4)],
        'y' => &[(0, 4, 2, 0), (4, 4, 1, -2)],
        'z' => &[(0, 4, 4, 4), (4, 4, 0, 0), (0, 0, 4, 0)],
        '{' => &[
            (3, 6, 2, 5),
            (2, 5, 2, 4),
            (2, 4, 1, 3),
            (1, 3, 2, 2),
            (2, 2, 2, 1),
            (2, 1, 3, 0),
        ],
        '|' => &[(2, 6, 2, 0)],
        '}' => &[
            (1, 6, 2, 5),
            (2, 5, 2, 4),
            (2, 4, 3, 3),
            (3, 3, 2, 2),
            (2, 2, 2, 1),
            (2, 1, 1, 0),
        ],
        '~' => &[(0, 3, 1, 4), (1, 4, 3, 2), (3, 2, 4, 3)],
        // Map typographic dashes to hyphen-minus so dialogue lines never show boxes.
        '—' | '–' => &[(1, 3, 3, 3)],
        // Fallback for other non-ASCII characters: compact hollow box.
        _ => &[(0, 0, 4, 0), (4, 0, 4, 6), (4, 6, 0, 6), (0, 6, 0, 0)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_valid_mesh(m: &Mesh, label: &str) {
        assert!(
            m.indices.len().is_multiple_of(3),
            "{label}: index count not a multiple of 3"
        );
        for t in m.indices.chunks(3) {
            for &idx in t {
                assert!(
                    (idx as usize) < m.vertices.len(),
                    "{label}: out-of-range index {idx} >= {}",
                    m.vertices.len()
                );
            }
            let v = [t[0], t[1], t[2]].map(|i| Vec3::from(m.vertices[i as usize].pos));
            let face = (v[1] - v[0]).cross(v[2] - v[0]);
            let n = Vec3::from(m.vertices[t[0] as usize].normal);
            assert!(
                face.dot(n) > 0.0,
                "{label}: winding {face:?} disagrees with normal {n:?}"
            );
        }
    }

    #[test]
    fn t1_text_mesh_valid_geometry() {
        let mut all_ascii = String::new();
        for code in 32u8..=126u8 {
            let ch = code as char;
            all_ascii.push(ch);
            let s = ch.to_string();
            let m = build_text_mesh(&s, DEFAULT_CAP_HEIGHT, 2.0, [255, 255, 255]);
            assert_valid_mesh(&m, &format!("glyph {code} ({ch:?})"));
            if ch == ' ' {
                assert!(m.indices.is_empty(), "space should emit no triangles");
            } else {
                assert!(
                    !m.indices.is_empty(),
                    "printable ASCII {code} ({ch:?}) must emit triangles"
                );
                for v in &m.vertices {
                    assert!((v.pos[2] - TEXT_Z).abs() < 1e-6);
                    assert_eq!(v.normal, [0.0, 0.0, 1.0]);
                    assert_eq!(v.color[3], Look::Glow as u8);
                }
            }
        }
        let full = build_text_mesh(&all_ascii, DEFAULT_CAP_HEIGHT, 1.4, [240, 245, 255]);
        assert_valid_mesh(&full, "full printable ASCII block");
        assert!(!full.indices.is_empty());

        // Word-wrap sanity checks.
        let wrapped = word_wrap("Light the three mountain beacons: 1/3 (33%)!", 18);
        assert!(wrapped.len() >= 2);
        for line in &wrapped {
            assert!(line.chars().count() <= 18, "line overflow: {line:?}");
        }
    }

    #[test]
    fn t1_panel_legibility_cap_height() {
        let panels = [
            (
                "dialogue",
                PanelSpec {
                    title: "MAREN",
                    body: "Welcome to Beacon Ridge! Light all three signal fires so the supply glider can land.",
                    footer: "Press A / X to continue",
                    width: 1.45,
                    height: 0.72,
                    cap_height: DEFAULT_CAP_HEIGHT,
                    accent: [215, 130, 55],
                    bg: [28, 34, 44],
                },
            ),
            (
                "objective",
                PanelSpec {
                    title: "OBJECTIVES",
                    body: "[x] Light campfire arrow\n[ ] Lower drawbridge\n[ ] Light landing beacons",
                    footer: "Progress: 1/3 (33%)",
                    width: 1.25,
                    height: 0.68,
                    cap_height: 0.058,
                    accent: [60, 165, 220],
                    bg: [24, 30, 40],
                },
            ),
            (
                "score",
                PanelSpec {
                    title: "RELAY DEPOT SCORE",
                    body: "Score: 1,250 pts\nBest:  1,800 pts\nWave:  2/3  Shield: 3/3",
                    footer: "Press button to replay",
                    width: 1.35,
                    height: 0.68,
                    cap_height: DEFAULT_CAP_HEIGHT,
                    accent: [80, 195, 165],
                    bg: [26, 30, 38],
                },
            ),
        ];

        for (name, spec) in panels {
            assert!(
                spec.cap_height >= 0.055,
                "{name}: cap height {} below 0.055 m minimum",
                spec.cap_height
            );
            assert!(
                cap_height_per_meter(spec.cap_height, 2.0) >= 0.025,
                "{name}: legibility at 2.0 m is {} < 0.025",
                cap_height_per_meter(spec.cap_height, 2.0)
            );
            let m = build_panel_mesh(&spec);
            assert_valid_mesh(&m, name);
            assert!(
                !m.indices.is_empty(),
                "{name}: panel mesh must not be empty"
            );
            assert!(
                m.vertices.iter().any(|v| v.color[3] == Look::Glow as u8),
                "{name}: panel must contain glowing legible text"
            );
            assert!(
                m.vertices.iter().any(|v| v.color[3] == Look::Plain as u8),
                "{name}: panel must contain dark backing surface"
            );
        }
    }
}
