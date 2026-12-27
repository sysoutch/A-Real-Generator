//! Finds the painted version whose colour tones are closest to the picture.
//!
//! The engine's colours change a lot from seed to seed. Each version is drawn from the angle
//! the picture was taken at, and compared cell by cell, ignoring brightness: pictures carry
//! the light they were taken in, models should not.

use crate::snapshot::{save, to_linear, Rgba, Solid};
use anyhow::{ensure, Context, Result};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

const SIZE: usize = 512;
const SEARCH_SIZE: usize = 128;
/// Alpha above which a pixel belongs to the object.
const SOLID: f32 = 0.9;
/// Pixels along a cell; small shifts between picture and model stay inside one.
const CELL: usize = 16;
/// Share of a cell that both must cover.
const FILLED: f32 = 0.6;
/// Full shine draws a white line around small previews.
const PREVIEW_RIM: f32 = 0.3;

pub struct Comparison {
    pub view: [f32; 2],
    /// Per version: 0 is equal, about 5 is easy to see. None when nothing could be compared.
    pub off: Vec<Option<f32>>,
    pub triangles: usize,
}

impl Comparison {
    pub fn closest(&self) -> usize {
        let score = |i: &usize| self.off[*i].unwrap_or(f32::MAX);
        (0..self.off.len()).min_by(|a, b| score(a).total_cmp(&score(b))).unwrap_or(0)
    }
}

/// `versions` are GLB files of one shape. Also draws each to a PNG beside it.
pub fn compare(picture: &Path, versions: &[PathBuf]) -> Result<Comparison> {
    let picture = image::open(picture).with_context(|| format!("cannot read {}", picture.display()))?.to_rgba8();
    let (width, height) = (picture.width() as usize, picture.height() as usize);
    let picture: Vec<Rgba> = picture.pixels().map(|p| p.0.map(|v| v as f32 / 255.0)).collect();
    let picture = |size| framed(&picture, width, height, size).context("the picture shows no object");

    ensure!(!versions.is_empty(), "there is nothing to compare");
    let first = Solid::load(&versions[0], SEARCH_SIZE * 2)?;
    let view = find_view(&first, &picture(SEARCH_SIZE)?);
    let target = picture(SIZE)?;
    let off = versions
        .par_iter()
        .map(|path| {
            let model = Solid::load(path, SIZE * 2)?;
            let draw = |size, rim| framed(&model.draw(view, size, rim), size, size, size).context("the model is empty");
            save(&smoothed(&draw(2 * SIZE, PREVIEW_RIM)?, 2 * SIZE), SIZE, &path.with_extension("png"))?;
            let drawn = draw(SIZE, 1.0)?;
            Ok(tone_distance(&drawn, &target, SIZE))
        })
        .collect::<Result<_>>()?;
    Ok(Comparison { view, off, triangles: first.triangles.len() })
}

/// Half the size, each pixel the mean of four, so edges are smooth.
fn smoothed(pixels: &[Rgba], size: usize) -> Vec<Rgba> {
    let half = size / 2;
    (0..half * half)
        .map(|i| {
            let at = i / half * 2 * size + i % half * 2;
            let four = [at, at + 1, at + size, at + size + 1].map(|k| pixels[k]);
            let alpha = four.iter().map(|p| p[3]).sum::<f32>();
            let colour = |c: usize| four.iter().map(|p| p[c] * p[3]).sum::<f32>() / alpha.max(1e-6);
            [colour(0), colour(1), colour(2), alpha / 4.0]
        })
        .collect()
}

/// Cuts out the object, scales its longer side to `size`, and centres it on a square.
fn framed(pixels: &[Rgba], width: usize, height: usize, size: usize) -> Option<Vec<Rgba>> {
    let solid = |i: &usize| pixels[*i][3] > SOLID;
    let inside: Vec<usize> = (0..width * height).filter(solid).collect();
    let (top, bottom) = (inside.first()? / width, inside.last()? / width);
    let left = inside.iter().map(|i| i % width).min()?;
    let right = inside.iter().map(|i| i % width).max()?;
    let (w, h) = (right - left + 1, bottom - top + 1);
    let scale = size as f32 / w.max(h) as f32;
    let (new_w, new_h) = (((w as f32 * scale).round() as usize).max(1), ((h as f32 * scale).round() as usize).max(1));
    let mut out = vec![[0.0; 4]; size * size];
    for y in 0..new_h {
        for x in 0..new_w {
            let from = |v: usize, limit: usize| (((v as f32 + 0.5) / scale) as usize).min(limit - 1);
            out[((size - new_h) / 2 + y) * size + (size - new_w) / 2 + x] =
                pixels[(top + from(y, h)) * width + left + from(x, w)];
        }
    }
    Some(out)
}

/// The angle where outline and colours fit best; the outline alone cannot tell front from back.
fn find_view(model: &Solid, target: &[Rgba]) -> [f32; 2] {
    let misfit = |view: [f32; 2]| {
        let Some(seen) = framed(&model.draw(view, SEARCH_SIZE, 1.0), SEARCH_SIZE, SEARCH_SIZE, SEARCH_SIZE) else {
            return f32::MAX;
        };
        let (mut both, mut either, mut colour) = (0.0, 0.0f32, 0.0);
        for (a, b) in seen.iter().zip(target) {
            let (a_in, b_in) = (a[3] > SOLID, b[3] > SOLID);
            either += (a_in || b_in) as u32 as f32;
            if a_in && b_in {
                both += 1.0;
                colour += (0..3).map(|c| (a[c] - b[c]).abs()).sum::<f32>() / 3.0;
            }
        }
        1.0 - both / either.max(1.0) + colour / f32::max(both, 1.0)
    };
    let best_of = |views: Vec<[f32; 2]>| {
        let scored: Vec<(f32, [f32; 2])> = views.into_par_iter().map(|v| (misfit(v), v)).collect();
        scored.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).map_or([0.0, 0.0], |b| b.1)
    };
    let turns = (0..18).flat_map(|a| [0.0, 20.0, 40.0].map(|e| [a as f32 * 20.0, e]));
    let mut best = best_of(turns.collect());
    for step in [10.0, 5.0, 3.0] {
        let around = [-step, 0.0, step];
        best = best_of(around.iter().flat_map(|i| around.map(|j| [best[0] + i, best[1] + j])).collect());
    }
    [best[0].rem_euclid(360.0), best[1]]
}

/// The two colour axes of CIE Lab: green to red, and blue to yellow.
fn tone(srgb: [f32; 3]) -> [f32; 2] {
    const TO_XYZ: [[f32; 3]; 3] = [[0.4124, 0.3576, 0.1805], [0.2126, 0.7152, 0.0722], [0.0193, 0.1192, 0.9505]];
    let linear = srgb.map(to_linear);
    let [x, y, z] = TO_XYZ.map(|row| {
        let value = (0..3).map(|c| row[c] * linear[c]).sum::<f32>() / row.iter().sum::<f32>();
        if value > 0.008856 { value.cbrt() } else { 7.787 * value + 16.0 / 116.0 }
    });
    [500.0 * (x - y), 200.0 * (y - z)]
}

fn tone_distance(a: &[Rgba], b: &[Rgba], size: usize) -> Option<f32> {
    let cells = size / CELL;
    let apart: Vec<f32> = (0..cells * cells)
        .filter_map(|cell| {
            let (mut sums, mut count) = ([[0.0; 3]; 2], 0.0);
            for i in 0..CELL * CELL {
                let at = (cell / cells * CELL + i / CELL) * size + cell % cells * CELL + i % CELL;
                if a[at][3] > SOLID && b[at][3] > SOLID {
                    count += 1.0;
                    for (sum, pixel) in sums.iter_mut().zip([a[at], b[at]]) {
                        (0..3).for_each(|c| sum[c] += pixel[c]);
                    }
                }
            }
            if count < FILLED * (CELL * CELL) as f32 {
                return None;
            }
            let [p, q] = sums.map(|sum| tone(sum.map(|v| v / count)));
            Some((p[0] - q[0]).hypot(p[1] - q[1]))
        })
        .collect();
    (!apart.is_empty()).then(|| apart.iter().sum::<f32>() / apart.len() as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEAL: [f32; 3] = [0.15, 0.33, 0.40];
    const NAVY: [f32; 3] = [0.16, 0.20, 0.36];

    fn plain([r, g, b]: [f32; 3]) -> Vec<Rgba> {
        vec![[r, g, b, 1.0]; 64 * 64]
    }

    #[test]
    fn tones_differ_by_colour_and_hardly_by_brightness() {
        let off = |a, b| tone_distance(&plain(a), &plain(b), 64).unwrap();
        assert_eq!(off(TEAL, TEAL), 0.0);
        assert!(off(TEAL, NAVY) > 10.0);
        assert!(off(TEAL, TEAL.map(|v| v * 0.85)) < 0.3 * off(TEAL, NAVY));
        assert!(tone([0.5; 3]).iter().all(|v| v.abs() < 0.05), "grey has no tone");
    }

    #[test]
    fn pixels_outside_the_shared_area_do_not_count() {
        let mut mixed = plain(TEAL);
        mixed.iter_mut().enumerate().filter(|(i, _)| i % 64 >= 32).for_each(|(_, p)| *p = [0.9, 0.1, 0.1, 0.0]);
        assert_eq!(tone_distance(&mixed, &plain(TEAL), 64), Some(0.0));
        assert_eq!(tone_distance(&vec![[0.0; 4]; 64 * 64], &plain(TEAL), 64), None);
    }

    #[test]
    fn framing_centres_the_object_and_fills_the_square() {
        let mut wide = vec![[0.0; 4]; 100 * 100];
        (20..30).for_each(|y| (10..50).for_each(|x| wide[y * 100 + x] = [1.0; 4]));
        let square = framed(&wide, 100, 100, 64).unwrap();
        assert_eq!(square[32 * 64][3], 1.0);
        assert_eq!(square[32 * 64 + 63][3], 1.0);
        assert_eq!(square[10 * 64 + 32][3], 0.0);
        assert!(framed(&vec![[0.0; 4]; 16], 4, 4, 64).is_none());
    }
}
