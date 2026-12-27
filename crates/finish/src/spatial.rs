//! Finds the closest point on a big triangle mesh, using a uniform grid.

use crate::mesh::{add, bounds, dot, scale, sub, Vec3};

pub struct Hit {
    pub triangle: usize,
    /// Weights of the triangle's three corners.
    pub barycentric: [f32; 3],
    pub distance: f32,
}

pub struct TriangleGrid {
    corners: Vec<[Vec3; 3]>,
    origin: Vec3,
    cell: f32,
    size: [i64; 3],
    /// `starts[c]..starts[c + 1]` is the slice of `items` that touches cell `c`.
    starts: Vec<u32>,
    items: Vec<u32>,
}

impl TriangleGrid {
    pub fn new(positions: &[Vec3], triangles: &[[u32; 3]], cell: f32) -> Self {
        let corners: Vec<[Vec3; 3]> =
            triangles.iter().map(|t| t.map(|i| positions[i as usize])).collect();
        let (origin, top) = bounds(positions);
        let size: [i64; 3] = std::array::from_fn(|k| ((top[k] - origin[k]) / cell) as i64 + 1);
        let mut grid = Self { corners, origin, cell, size, starts: vec![], items: vec![] };

        let mut starts = vec![0u32; (size[0] * size[1] * size[2]) as usize + 1];
        for t in &grid.corners {
            grid.for_cells(t, |c| starts[c + 1] += 1);
        }
        for c in 1..starts.len() {
            starts[c] += starts[c - 1];
        }
        let mut items = vec![0u32; *starts.last().unwrap() as usize];
        let mut next = starts.clone();
        for (i, t) in grid.corners.iter().enumerate() {
            grid.for_cells(t, |c| {
                items[next[c] as usize] = i as u32;
                next[c] += 1;
            });
        }
        grid.starts = starts;
        grid.items = items;
        grid
    }

    fn cell_of(&self, p: Vec3) -> [i64; 3] {
        std::array::from_fn(|k| ((p[k] - self.origin[k]) / self.cell).floor() as i64)
    }

    fn index(&self, c: [i64; 3]) -> usize {
        (c[0] + self.size[0] * (c[1] + self.size[1] * c[2])) as usize
    }

    fn for_cells(&self, triangle: &[Vec3; 3], mut visit: impl FnMut(usize)) {
        let (lo, hi) = bounds(triangle);
        let (lo, hi) = (self.cell_of(lo), self.cell_of(hi));
        for z in lo[2]..=hi[2].min(self.size[2] - 1) {
            for y in lo[1]..=hi[1].min(self.size[1] - 1) {
                for x in lo[0]..=hi[0].min(self.size[0] - 1) {
                    visit(self.index([x, y, z]));
                }
            }
        }
    }

    /// The closest point no further than `reach`. Searches outwards ring by ring.
    pub fn closest(&self, p: Vec3, reach: f32) -> Option<Hit> {
        let centre = self.cell_of(p);
        let mut best: Option<Hit> = None;
        for ring in 0i64.. {
            // Cells in this ring are at least this far from the point.
            let nearest_possible = (ring - 1).max(0) as f32 * self.cell;
            let limit = best.as_ref().map_or(reach, |b| b.distance);
            if nearest_possible > limit {
                break;
            }
            let from: [i64; 3] = std::array::from_fn(|k| (centre[k] - ring).max(0));
            let to: [i64; 3] = std::array::from_fn(|k| (centre[k] + ring).min(self.size[k] - 1));
            for z in from[2]..=to[2] {
                for y in from[1]..=to[1] {
                    let on_shell = (z - centre[2]).abs() == ring || (y - centre[1]).abs() == ring;
                    let mut x = from[0];
                    while x <= to[0] {
                        if on_shell || (x - centre[0]).abs() == ring {
                            self.search_cell([x, y, z], p, reach, &mut best);
                            x += 1;
                        } else {
                            x = (centre[0] + ring).max(x + 1); // skip the inside of the ring
                        }
                    }
                }
            }
        }
        best
    }

    fn search_cell(&self, cell: [i64; 3], p: Vec3, reach: f32, best: &mut Option<Hit>) {
        let c = self.index(cell);
        for &i in &self.items[self.starts[c] as usize..self.starts[c + 1] as usize] {
            let (barycentric, distance) = closest_on_triangle(p, &self.corners[i as usize]);
            if distance <= best.as_ref().map_or(reach, |b| b.distance) {
                *best = Some(Hit { triangle: i as usize, barycentric, distance });
            }
        }
    }
}

/// Corner weights of the closest point, and its distance (Ericson, Real-Time Collision Detection).
pub fn closest_on_triangle(p: Vec3, [a, b, c]: &[Vec3; 3]) -> ([f32; 3], f32) {
    let weights = closest_weights(p, *a, *b, *c);
    let point = add(add(scale(*a, weights[0]), scale(*b, weights[1])), scale(*c, weights[2]));
    let offset = sub(p, point);
    (weights, dot(offset, offset).sqrt())
}

fn closest_weights(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> [f32; 3] {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return [1.0, 0.0, 0.0];
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return [0.0, 1.0, 0.0];
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return [1.0 - v, v, 0.0];
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return [0.0, 0.0, 1.0];
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return [1.0 - w, 0.0, w];
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return [0.0, 1.0 - w, w];
    }
    let total = va + vb + vc;
    if total <= 0.0 {
        return [1.0, 0.0, 0.0]; // a triangle without area
    }
    [va / total, vb / total, vc / total]
}
