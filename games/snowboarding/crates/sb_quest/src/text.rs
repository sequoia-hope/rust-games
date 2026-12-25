//! The words in the headset: one sheet of the game's own font (Rajdhani,
//! as the flat game's HUD), drawn once on the CPU, from which every line of
//! every panel is laid out as quads. Nothing is rasterised while riding: a
//! clock that changes every frame costs a few dozen vertices.

use std::sync::Arc;

use pk_canvas::{Canvas, FontBook};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/rajdhani/Rajdhani-Bold.ttf");

/// The font's size on the sheet, and each character's cell there: the pen
/// starts `PAD` in from its left, on a baseline `BASE` down from its top.
const PX: f32 = 56.0;
const CELL: (u32, u32) = (64, 80);
const PAD: f32 = 6.0;
const BASE: f32 = 58.0;
const COLUMNS: u32 = 16;
const FIRST: u8 = 32;
const COUNT: u32 = 95;

/// One quad of a line: its corners (left, bottom, right, top) from the
/// line's start on its baseline, in the line's own size, and where it is on
/// the sheet (left, top, right, bottom, 0 .. 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub rect: [f32; 4],
    pub uv: [f32; 4],
}

/// The sheet: one byte a pixel, how solid.
pub struct Atlas {
    pub w: u32,
    pub h: u32,
    pub pixels: Vec<u8>,
    /// Each character's advance, in ems.
    advance: Vec<f32>,
}

impl Atlas {
    pub fn new() -> Atlas {
        let mut book = FontBook::new();
        book.add(
            "Rajdhani",
            Arc::from(FONT),
            (100.0, 900.0),
            false,
            "Rajdhani-Bold.ttf",
        );
        let (w, h) = (CELL.0 * COLUMNS, CELL.1 * (COUNT + 1).div_ceil(COLUMNS));
        let mut g = Canvas::with_fonts(w, h, Arc::new(book));
        g.set_font(&format!("700 {PX}px Rajdhani"));
        g.set_fill_style("#ffffff");
        g.set_text_align("left");
        g.set_text_baseline("alphabetic");
        let mut advance = Vec::with_capacity(COUNT as usize);
        for i in 0..COUNT {
            let s = ((FIRST + i as u8) as char).to_string();
            let (x, y) = cell(i);
            g.fill_text(&s, f64::from(x as f32 + PAD), f64::from(y as f32 + BASE));
            advance.push(g.measure_text(&s).width as f32 / PX);
        }
        // The last cell is solid: what a plate is drawn with.
        let (x, y) = cell(COUNT);
        g.fill_rect(
            f64::from(x),
            f64::from(y),
            f64::from(CELL.0),
            f64::from(CELL.1),
        );
        let pixels = g
            .to_rgba()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| p[3])
            .collect();
        Atlas {
            w,
            h,
            pixels,
            advance,
        }
    }

    fn index(c: char) -> u32 {
        let c = if c.is_ascii() && (c as u8) >= FIRST && (c as u8) < FIRST + COUNT as u8 {
            c as u8
        } else {
            b'?'
        };
        u32::from(c - FIRST)
    }

    /// How wide `text` is, in ems.
    pub fn width(&self, text: &str) -> f32 {
        text.chars()
            .map(|c| self.advance[Self::index(c) as usize])
            .sum()
    }

    /// `text` as quads, in ems from the start of its baseline.
    pub fn line(&self, text: &str) -> Vec<Quad> {
        let mut pen = 0.0;
        let mut out = Vec::with_capacity(text.len());
        for c in text.chars() {
            let i = Self::index(c);
            if c != ' ' {
                let (x, y) = cell(i);
                out.push(Quad {
                    rect: [
                        pen - PAD / PX,
                        -(CELL.1 as f32 - BASE) / PX,
                        pen + (CELL.0 as f32 - PAD) / PX,
                        BASE / PX,
                    ],
                    uv: self.uv(x, y, CELL.0, CELL.1),
                });
            }
            pen += self.advance[i as usize];
        }
        out
    }

    /// The middle of the solid cell.
    pub fn solid(&self) -> [f32; 2] {
        let (x, y) = cell(COUNT);
        let uv = self.uv(x + CELL.0 / 4, y + CELL.1 / 4, CELL.0 / 2, CELL.1 / 2);
        [0.5 * (uv[0] + uv[2]), 0.5 * (uv[1] + uv[3])]
    }

    fn uv(&self, x: u32, y: u32, w: u32, h: u32) -> [f32; 4] {
        [
            x as f32 / self.w as f32,
            y as f32 / self.h as f32,
            (x + w) as f32 / self.w as f32,
            (y + h) as f32 / self.h as f32,
        ]
    }
}

impl Default for Atlas {
    fn default() -> Self {
        Self::new()
    }
}

fn cell(i: u32) -> (u32, u32) {
    ((i % COLUMNS) * CELL.0, (i / COLUMNS) * CELL.1)
}

/// The height of a capital, in ems: what a line's size is judged by.
pub const CAP: f32 = 0.62;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_character_is_drawn_inside_its_own_cell() {
        let a = Atlas::new();
        assert_eq!(a.pixels.len(), (a.w * a.h) as usize);
        let ink = |x0: u32, y0: u32, w: u32, h: u32| {
            (y0..y0 + h)
                .flat_map(|y| (x0..x0 + w).map(move |x| (x, y)))
                .filter(|(x, y)| a.pixels[(y * a.w + x) as usize] > 40)
                .count()
        };
        for i in 1..COUNT {
            let (x, y) = cell(i);
            let c = (FIRST + i as u8) as char;
            assert!(ink(x, y, CELL.0, CELL.1) > 20, "{c:?} is drawn");
            // Nothing on the cell's own edges: no character spills into
            // its neighbour.
            let edge = ink(x, y, CELL.0, 1)
                + ink(x, y + CELL.1 - 1, CELL.0, 1)
                + ink(x, y, 1, CELL.1)
                + ink(x + CELL.0 - 1, y, 1, CELL.1);
            assert_eq!(edge, 0, "{c:?} touches the edge of its cell");
        }
        let s = a.solid();
        let (sx, sy) = ((s[0] * a.w as f32) as u32, (s[1] * a.h as f32) as u32);
        assert_eq!(a.pixels[(sy * a.w + sx) as usize], 255);
    }

    #[test]
    fn a_line_advances_by_its_characters() {
        let a = Atlas::new();
        assert!(a.width("W") > a.width("i"));
        assert!((a.width("1:07.42") - a.line("1:07.42").last().unwrap().rect[0]).abs() < 1.0);
        assert_eq!(a.line("a b").len(), 2, "a space is no quad");
        assert_eq!(a.width("é"), a.width("?"), "what the sheet lacks is a ?");
    }
}
