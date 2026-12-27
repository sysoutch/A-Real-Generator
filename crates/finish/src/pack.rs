//! Arranges UV pieces on one square as large as they fit.
//!
//! Every piece is drawn as a mask on a coarse grid, padding included, and dropped into the
//! first free spot, biggest piece first. Small pieces so end up in the gaps of big ones.

use crate::merge::{Piece, Vec2};
use anyhow::{ensure, Result};
use rayon::prelude::*;

/// Grid cells along the square. Finer packs tighter but takes longer.
const GRID: usize = 1024;
/// Angles tried when looking for the direction a piece is slimmest in.
const SLIM_ANGLES: usize = 24;
/// Each piece is tried upright and turned by quarter turns.
const TURNS: usize = 4;
/// Attempts at finding the largest size at which everything fits.
const SIZE_TRIES: usize = 8;
/// Share of the square that pieces are first hoped to cover.
const HOPED_FILL: f64 = 0.6;

const WORD: usize = 64;

/// Rows of bits, one bit per cell.
struct Mask {
    width: usize,
    height: usize,
    words: usize,
    bits: Vec<u64>,
}

impl Mask {
    fn new(width: usize, height: usize) -> Self {
        let words = width.div_ceil(WORD);
        Self { width, height, words, bits: vec![0; words * height] }
    }
    fn set(&mut self, x: usize, y: usize) {
        self.bits[y * self.words + x / WORD] |= 1 << (x % WORD);
    }
    /// Whether `piece`, moved to (x, y), covers a cell that is already taken.
    fn collides(&self, piece: &Mask, x: usize, y: usize) -> bool {
        let (first, shift) = (x / WORD, x % WORD);
        (0..piece.height).any(|row| {
            let taken = &self.bits[(y + row) * self.words..][..self.words];
            let wanted = &piece.bits[row * piece.words..][..piece.words];
            wanted.iter().enumerate().any(|(i, &w)| {
                let here = taken.get(first + i).copied().unwrap_or(0) >> shift;
                let next = if shift == 0 { 0 } else { taken.get(first + i + 1).copied().unwrap_or(0) << (WORD - shift) };
                w & (here | next) != 0
            })
        })
    }
    fn add(&mut self, piece: &Mask, x: usize, y: usize) {
        for row in 0..piece.height {
            for column in 0..piece.width {
                if piece.bits[row * piece.words + column / WORD] >> (column % WORD) & 1 == 1 {
                    self.set(x + column, y + row);
                }
            }
        }
    }
}

/// Returns the pieces' new coordinates, 0 to 1. `padding` is in texels of a square with
/// `resolution` texels along each side.
pub fn pack(pieces: &[Piece], resolution: u32, padding: u32) -> Result<Vec<Vec<Vec2>>> {
    let upright: Vec<Vec<Vec2>> = pieces.par_iter().map(|p| turn(&p.uv, slimmest_angle(&p.uv))).collect();
    let area: f64 = pieces
        .iter()
        .zip(&upright)
        .flat_map(|(p, uv)| p.triangles.iter().map(|t| crate::flatten::flat_area(t.map(|i| uv[i as usize])).abs()))
        .sum();
    ensure!(area > 0.0, "the UV pieces have no size");
    let spacing = padding as f64 / resolution as f64;

    let mut order: Vec<usize> = (0..pieces.len()).collect();
    let bulk = |i: usize| { let s = extent(&upright[i]); s[0] + s[1] };
    order.sort_by(|&a, &b| bulk(b).total_cmp(&bulk(a)));

    // Sizes between the largest known to fit and the smallest known not to.
    let (mut fits, mut too_big) = (0.0, (1.0 / area).sqrt());
    let mut best = None;
    for i in 0..SIZE_TRIES {
        let size = if i == 0 { too_big * HOPED_FILL.sqrt() } else { (fits + too_big) / 2.0 };
        match arrange(pieces, &upright, &order, size, spacing) {
            Some(result) => (fits, best) = (size, Some(result)),
            None => too_big = size,
        }
    }
    best.ok_or_else(|| anyhow::anyhow!("the UV pieces did not fit on one texture"))
}

fn arrange(pieces: &[Piece], upright: &[Vec<Vec2>], order: &[usize], size: f64, spacing: f64) -> Option<Vec<Vec<Vec2>>> {
    let mut square = Mask::new(GRID, GRID);
    let mut placed = vec![vec![]; pieces.len()];
    for &i in order {
        let options: Vec<(Mask, Vec<Vec2>)> = (0..TURNS)
            .into_par_iter()
            .map(|quarter| {
                let turned = turn(&upright[i], quarter as f64 * std::f64::consts::FRAC_PI_2);
                draw(&pieces[i].triangles, &turned, size, spacing)
            })
            .collect();
        // The spot that reaches least far down keeps the free space in one block.
        let (_, x, y, option) = options
            .par_iter()
            .enumerate()
            .filter_map(|(n, (mask, _))| first_spot(&square, mask).map(|(x, y)| (y + mask.height, x, y, n)))
            .min()?;
        let (mask, uv) = &options[option];
        square.add(mask, x, y);
        let offset = [x as f64 / GRID as f64, y as f64 / GRID as f64];
        placed[i] = uv.iter().map(|p| [p[0] + offset[0], p[1] + offset[1]]).collect();
    }
    Some(placed)
}

fn first_spot(square: &Mask, piece: &Mask) -> Option<(usize, usize)> {
    /// Big pieces need not be tried at every single cell.
    const CELLS_PER_STEP: usize = 48;
    let step = 1 + piece.width.min(piece.height) / CELLS_PER_STEP;
    let rows = square.height.checked_sub(piece.height)? / step;
    let columns = square.width.checked_sub(piece.width)? / step;
    (0..=rows).into_par_iter().find_map_first(|row| {
        (0..=columns).map(|c| (c * step, row * step)).find(|&(x, y)| !square.collides(piece, x, y))
    })
}

/// Draws a piece with half the spacing around it. Also returns its coordinates relative to
/// the mask's corner, as shares of the square.
fn draw(triangles: &[[u32; 3]], uv: &[Vec2], size: f64, spacing: f64) -> (Mask, Vec<Vec2>) {
    let lowest: Vec2 = std::array::from_fn(|k| uv.iter().map(|p| p[k]).fold(f64::MAX, f64::min));
    let margin = spacing / 2.0;
    let uv: Vec<Vec2> =
        uv.iter().map(|p| std::array::from_fn(|k| (p[k] - lowest[k]) * size + margin)).collect();
    let cells = |k: usize| {
        let reach = uv.iter().map(|p| p[k]).fold(0.0, f64::max) + margin;
        (reach * GRID as f64).ceil().max(1.0) as usize
    };
    let mut mask = Mask::new(cells(0), cells(1));
    // A cell counts once any part of it may lie within the margin.
    let reach = margin * GRID as f64 + std::f64::consts::FRAC_1_SQRT_2;
    for t in triangles {
        let corners = t.map(|i| uv[i as usize].map(|v| v * GRID as f64));
        let range = |k: usize, limit: usize| {
            let lo = corners.iter().map(|c| c[k]).fold(f64::MAX, f64::min) - reach;
            let hi = corners.iter().map(|c| c[k]).fold(f64::MIN, f64::max) + reach;
            (lo.max(0.0) as usize)..(hi.ceil() as usize).min(limit)
        };
        for y in range(1, mask.height) {
            for x in range(0, mask.width) {
                if distance_to_triangle([x as f64 + 0.5, y as f64 + 0.5], &corners) <= reach {
                    mask.set(x, y);
                }
            }
        }
    }
    (mask, uv)
}

fn distance_to_triangle(p: Vec2, corners: &[Vec2; 3]) -> f64 {
    let mut nearest = f64::MAX;
    let (mut left, mut right) = (false, false);
    for k in 0..3 {
        let (a, b) = (corners[k], corners[(k + 1) % 3]);
        let (ab, ap) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
        let side = ab[0] * ap[1] - ab[1] * ap[0];
        left |= side > 0.0;
        right |= side < 0.0;
        let t = ((ap[0] * ab[0] + ap[1] * ab[1]) / (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-18)).clamp(0.0, 1.0);
        nearest = nearest.min((ap[0] - t * ab[0]).hypot(ap[1] - t * ab[1]));
    }
    if left && right { nearest } else { 0.0 }
}

fn turn(uv: &[Vec2], angle: f64) -> Vec<Vec2> {
    let (sin, cos) = angle.sin_cos();
    uv.iter().map(|p| [cos * p[0] - sin * p[1], sin * p[0] + cos * p[1]]).collect()
}

fn extent(uv: &[Vec2]) -> Vec2 {
    std::array::from_fn(|k| {
        let values = || uv.iter().map(|p| p[k]);
        values().fold(f64::MIN, f64::max) - values().fold(f64::MAX, f64::min)
    })
}

/// The angle at which the piece fills its bounding box best.
fn slimmest_angle(uv: &[Vec2]) -> f64 {
    let box_area = |angle: f64| { let s = extent(&turn(uv, angle)); s[0] * s[1] };
    (0..SLIM_ANGLES)
        .map(|i| i as f64 / SLIM_ANGLES as f64 * std::f64::consts::FRAC_PI_2)
        .min_by(|&a, &b| box_area(a).total_cmp(&box_area(b)))
        .unwrap_or(0.0)
}
