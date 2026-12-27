//! Copies the raw mesh's materials onto the unwrapped surface's textures.

use crate::mesh::{bounds, DenseMesh, Pbr, Vec3};
use crate::spatial::TriangleGrid;
use crate::unwrap::{Unwrapped, PADDING};
use rayon::prelude::*;

/// Search cells along the model's longest side.
const SEARCH_CELLS: f32 = 256.0;
/// How far to look for a colour, as a share of the model's size.
const REACH: f32 = 0.1;
/// Lets a texel on the shared edge of two triangles belong to both.
const EDGE_TOLERANCE: f32 = -1e-3;
const FALLBACK: Pbr = [0.5, 0.5, 0.5, 0.0, 0.6, 1.0];

/// Two images of 8-bit red, green, blue.
pub struct Textures {
    pub width: usize,
    pub height: usize,
    pub base_color: Vec<u8>,
    /// Roughness in green and metallic in blue, as glTF expects.
    pub metallic_roughness: Vec<u8>,
}

pub fn bake(target: &Unwrapped, source: &DenseMesh) -> Textures {
    let (lo, hi) = bounds(&source.positions);
    let longest = (0..3).map(|k| hi[k] - lo[k]).fold(0.0, f32::max);
    let search = TriangleGrid::new(&source.positions, &source.triangles, longest / SEARCH_CELLS);
    let material = |p: Vec3| -> Pbr {
        search.closest(p, longest * REACH).map_or(FALLBACK, |hit| {
            let corners = source.triangles[hit.triangle].map(|i| source.colors[i as usize]);
            std::array::from_fn(|c| (0..3).map(|k| corners[k][c] * hit.barycentric[k]).sum())
        })
    };

    let painted: Vec<(usize, Pbr)> = target
        .triangles
        .par_iter()
        .flat_map_iter(|t| texels(target, t).into_iter().map(|(i, p)| (i, material(p))))
        .collect();

    let mut pixels: Vec<Option<Pbr>> = vec![None; target.width * target.height];
    for (i, value) in painted {
        pixels[i] = Some(value);
    }
    for _ in 0..PADDING {
        spread_one_texel(&mut pixels, target.width);
    }

    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut textures = Textures {
        width: target.width,
        height: target.height,
        base_color: Vec::with_capacity(pixels.len() * 3),
        metallic_roughness: Vec::with_capacity(pixels.len() * 3),
    };
    for pixel in pixels {
        let [r, g, b, metallic, roughness, _] = pixel.unwrap_or(FALLBACK);
        textures.base_color.extend([byte(r), byte(g), byte(b)]);
        textures.metallic_roughness.extend([0, byte(roughness), byte(metallic)]);
    }
    textures
}

/// The texels a triangle covers, each with its position on the surface.
fn texels(target: &Unwrapped, triangle: &[u32; 3]) -> Vec<(usize, Vec3)> {
    let size = [target.width as f32, target.height as f32];
    let [a, b, c] = triangle.map(|i| {
        let uv = target.uvs[i as usize];
        [uv[0] * size[0], uv[1] * size[1]]
    });
    let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    if area.abs() < 1e-9 {
        return vec![];
    }
    let corners = triangle.map(|i| target.positions[i as usize]);
    let range = |k: usize| {
        let lo = a[k].min(b[k]).min(c[k]).floor().max(0.0) as usize;
        let hi = a[k].max(b[k]).max(c[k]).ceil().min(size[k]) as usize;
        lo..hi
    };
    let mut found = vec![];
    for y in range(1) {
        for x in range(0) {
            let p = [x as f32 + 0.5, y as f32 + 0.5];
            let wb = ((p[0] - a[0]) * (c[1] - a[1]) - (p[1] - a[1]) * (c[0] - a[0])) / area;
            let wc = ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) / area;
            let w = [1.0 - wb - wc, wb, wc];
            if w.iter().all(|&v| v >= EDGE_TOLERANCE) {
                let position = std::array::from_fn(|k| (0..3).map(|i| corners[i][k] * w[i]).sum());
                found.push((y * target.width + x, position));
            }
        }
    }
    found
}

/// Grows every piece by one texel into the empty space around it.
fn spread_one_texel(pixels: &mut [Option<Pbr>], width: usize) {
    let height = pixels.len() / width;
    let grown: Vec<(usize, Pbr)> = (0..pixels.len())
        .into_par_iter()
        .filter(|&i| pixels[i].is_none())
        .filter_map(|i| {
            let (x, y) = (i % width, i / width);
            let mut sum = [0.0; 6];
            let mut count = 0.0;
            for ny in y.saturating_sub(1)..=(y + 1).min(height - 1) {
                for nx in x.saturating_sub(1)..=(x + 1).min(width - 1) {
                    if let Some(value) = pixels[ny * width + nx] {
                        sum = std::array::from_fn(|c| sum[c] + value[c]);
                        count += 1.0;
                    }
                }
            }
            (count > 0.0).then(|| (i, sum.map(|v| v / count)))
        })
        .collect();
    for (i, value) in grown {
        pixels[i] = Some(value);
    }
}
