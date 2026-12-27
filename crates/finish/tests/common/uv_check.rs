//! Checks a UV map by drawing it: overlapping triangles and uneven sizes.

use finish::mesh::{cross, dot, sub};
use finish::unwrap::Unwrapped;

pub struct UvCheck {
    /// Pixels claimed by more than one triangle, as a share of the pixels in use.
    pub overlap: f32,
    /// Share of the texture in use.
    pub filled: f32,
    /// How much bigger or smaller than usual triangles are drawn, by surface area:
    /// for 99% of the surface, and the worst triangle.
    pub stretch_99: f32,
    pub stretch_worst: f32,
}

pub fn check(result: &Unwrapped) -> UvCheck {
    let size = [result.width as f32, result.height as f32];
    let uv = |i: u32| [result.uvs[i as usize][0] * size[0], result.uvs[i as usize][1] * size[1]];
    let mut used = vec![false; result.width * result.height];
    let (mut filled, mut twice) = (0usize, 0usize);
    let mut scales = vec![];
    for t in &result.triangles {
        let [a, b, c] = t.map(uv);
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        let [p, q, r] = t.map(|i| result.positions[i as usize]);
        let n = cross(sub(q, p), sub(r, p));
        let real = dot(n, n).sqrt();
        if real > 1e-7 {
            scales.push(((area.abs() / real).sqrt(), real));
        }
        let lo = |k: usize| a[k].min(b[k]).min(c[k]) as usize;
        let hi = |k: usize| a[k].max(b[k]).max(c[k]).ceil() as usize;
        for y in lo(1)..hi(1).min(result.height) {
            for x in lo(0)..hi(0).min(result.width) {
                let s = [x as f32 + 0.5, y as f32 + 0.5];
                let side = |a: [f32; 2], b: [f32; 2]| {
                    ((b[0] - a[0]) * (s[1] - a[1]) - (b[1] - a[1]) * (s[0] - a[0])) / area
                };
                // Well inside only, so that shared edges do not count twice.
                if side(a, b) > 0.02 && side(b, c) > 0.02 && side(c, a) > 0.02 {
                    let slot = &mut used[y * result.width + x];
                    twice += *slot as usize;
                    filled += !*slot as usize;
                    *slot = true;
                }
            }
        }
    }
    scales.sort_by(|a, b| a.0.total_cmp(&b.0));
    let usual = scales[scales.len() / 2].0;
    let mut off: Vec<(f32, f32)> =
        scales.iter().map(|&(s, area)| ((s / usual).max(usual / s.max(1e-9)), area)).collect();
    off.sort_by(|a, b| a.0.total_cmp(&b.0));
    let total: f32 = off.iter().map(|o| o.1).sum();
    let mut seen = 0.0;
    let stretch_99 = off.iter().find(|o| { seen += o.1; seen >= 0.99 * total }).unwrap().0;
    UvCheck {
        overlap: twice as f32 / filled as f32,
        filled: filled as f32 / used.len() as f32,
        stretch_99,
        stretch_worst: off.last().unwrap().0,
    }
}
