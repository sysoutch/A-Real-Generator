//! Rebuilds the outside of a torn mesh as one closed shell.
//!
//! 1. Measure the distance from every grid node to the nearest triangle.
//! 2. Flood in from the outside; nodes near a triangle act as a wall, so small
//!    tears are sealed and everything hidden inside stays inside. Wider tears are closed
//!    where they lead into a hollow body.
//! 3. Fill pinches, extract the boundary of the flooded region and smooth off the grid steps.
//! 4. Pull the shell back onto the original, since the wall made everything fatter.

use crate::mesh::{add, bounds, cross, dot, scale, sub, DenseMesh, Mesh, Vec3};
use crate::pinch::remove_pinches;
use crate::rooms::close_rooms;
use crate::spatial::{closest_on_triangle, TriangleGrid};
use anyhow::{ensure, Result};
use fast_surface_nets::ndshape::RuntimeShape;
use fast_surface_nets::{surface_nets, SurfaceNetsBuffer};
use rayon::prelude::*;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// Wall half-thickness in cells. Above half a cell the flood cannot leak through.
const WALL: f32 = 0.8;
/// Empty cells around the model, so the flood can reach every side.
const MARGIN: usize = 4;
/// Depth given to filled gaps, in cells: solid, but barely moving the surface.
const JUST_SOLID: f32 = 1e-3;
const SMOOTHING_ROUNDS: usize = 6;
/// Irons out the wrinkles that pulling leaves, which would each become a UV piece.
const FINAL_ROUNDS: usize = 8;
/// Taubin smoothing: a shrinking step and a slightly larger growing step.
const SMOOTHING_STEPS: [f32; 2] = [0.5, -0.53];

/// Gap left above the original, in cells.
const SKIN: f32 = 0.1;
/// The same for sheets with open space right behind them. Any thinner, and front and back
/// poke through each other once there are fewer triangles.
const THIN_SKIN: f32 = 0.3;
/// How far behind the surface to look for open space, in cells. Beyond the wall itself.
const THIN_PROBE: f32 = WALL + 0.5;
/// Vertices further out than this, in cells, span a sealed gap and stay where they are.
const PULL_REACH: f32 = 1.5;

struct Grid {
    origin: Vec3,
    cell: f32,
    size: [usize; 3],
}

impl Grid {
    fn around(points: &[Vec3], resolution: u32) -> Self {
        let (lo, hi) = bounds(points);
        let longest = (0..3).map(|k| hi[k] - lo[k]).fold(0.0, f32::max);
        let cell = longest / resolution as f32;
        Self {
            origin: lo.map(|v| v - MARGIN as f32 * cell),
            cell,
            size: std::array::from_fn(|k| ((hi[k] - lo[k]) / cell).ceil() as usize + 2 * MARGIN + 1),
        }
    }
    fn len(&self) -> usize {
        self.size.iter().product()
    }
    fn index(&self, n: [usize; 3]) -> usize {
        n[0] + self.size[0] * (n[1] + self.size[1] * n[2])
    }
    /// Index of the node closest to a point inside the grid.
    fn nearest(&self, p: Vec3) -> usize {
        self.index(std::array::from_fn(|k| {
            let n = ((p[k] - self.origin[k]) / self.cell).round().max(0.0) as usize;
            n.min(self.size[k] - 1)
        }))
    }
    fn position(&self, n: Vec3) -> Vec3 {
        add(self.origin, scale(n, self.cell))
    }
}

pub fn outer_surface(source: &DenseMesh, resolution: u32) -> Result<Mesh> {
    let grid = Grid::around(&source.positions, resolution);
    ensure!(grid.cell > 0.0 && grid.cell.is_finite(), "the mesh has no size");
    let distances = distance_field(source, &grid);
    let mut outside = flood_from_corner(&distances, &grid);
    close_rooms(&mut outside, grid.size);

    let wall = WALL * grid.cell;
    let mut field: Vec<f32> = distances
        .par_iter()
        .zip(&outside)
        .map(|(&d, &out)| match (out, d <= wall) {
            (true, _) => d - wall,
            (false, true) => (d - wall).min(-1e-6),
            (false, false) => -grid.cell, // a hollow inside: solid as far as we care
        })
        .collect();

    remove_pinches(&mut field, grid.size, -JUST_SOLID * grid.cell);

    let mut buffer = SurfaceNetsBuffer::default();
    let shape = RuntimeShape::<u32, 3>::new(grid.size.map(|s| s as u32));
    surface_nets(&field, &shape, [0; 3], grid.size.map(|s| s as u32 - 1), &mut buffer);
    ensure!(!buffer.indices.is_empty(), "no surface was found");

    let mut mesh = Mesh {
        positions: buffer.positions.iter().map(|&p| grid.position(p)).collect(),
        triangles: buffer.indices.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect(),
    };
    smooth(&mut mesh, SMOOTHING_ROUNDS);
    pull_onto(&mut mesh, source, &grid, &outside);
    smooth(&mut mesh, FINAL_ROUNDS);
    if signed_volume(&mesh) < 0.0 {
        mesh.triangles.iter_mut().for_each(|t| t.swap(1, 2));
    }
    Ok(mesh)
}

/// Distance from each node to the nearest triangle, exact only near triangles.
fn distance_field(source: &DenseMesh, grid: &Grid) -> Vec<f32> {
    let band = (WALL + 1.0) * grid.cell;
    // Positive floats sort the same as their bits, so an integer minimum works.
    let nodes: Vec<AtomicU32> = (0..grid.len()).map(|_| AtomicU32::new(band.to_bits())).collect();
    source.triangles.par_iter().for_each(|t| {
        let corners = t.map(|i| source.positions[i as usize]);
        let (lo, hi) = bounds(&corners);
        let node = |v: f32, k: usize| (v - grid.origin[k]) / grid.cell;
        let from: [usize; 3] = std::array::from_fn(|k| node(lo[k] - band, k).ceil().max(0.0) as usize);
        let to: [usize; 3] =
            std::array::from_fn(|k| (node(hi[k] + band, k).floor() as usize).min(grid.size[k] - 1));
        for z in from[2]..=to[2] {
            for y in from[1]..=to[1] {
                for x in from[0]..=to[0] {
                    let p = grid.position([x as f32, y as f32, z as f32]);
                    let (_, distance) = closest_on_triangle(p, &corners);
                    nodes[grid.index([x, y, z])].fetch_min(distance.to_bits(), Relaxed);
                }
            }
        }
    });
    nodes.into_iter().map(|n| f32::from_bits(n.into_inner())).collect()
}

fn flood_from_corner(distances: &[f32], grid: &Grid) -> Vec<bool> {
    let wall = WALL * grid.cell;
    let mut outside = vec![false; distances.len()];
    let mut pending = vec![[0usize; 3]];
    outside[0] = true;
    while let Some(n) = pending.pop() {
        for k in 0..3 {
            for step in [-1i64, 1] {
                let Some(v) = n[k].checked_add_signed(step as isize) else { continue };
                if v >= grid.size[k] {
                    continue;
                }
                let mut next = n;
                next[k] = v;
                let i = grid.index(next);
                if !outside[i] && distances[i] > wall {
                    outside[i] = true;
                    pending.push(next);
                }
            }
        }
    }
    outside
}

fn smooth(mesh: &mut Mesh, rounds: usize) {
    for _ in 0..rounds {
        for step in SMOOTHING_STEPS {
            let mut sums = vec![([0.0f32; 3], 0.0f32); mesh.positions.len()];
            for t in &mesh.triangles {
                for k in 0..3 {
                    let (a, b) = (t[k] as usize, t[(k + 1) % 3] as usize);
                    sums[a] = (add(sums[a].0, mesh.positions[b]), sums[a].1 + 1.0);
                    sums[b] = (add(sums[b].0, mesh.positions[a]), sums[b].1 + 1.0);
                }
            }
            mesh.positions.par_iter_mut().zip(&sums).for_each(|(p, (sum, count))| {
                if *count > 0.0 {
                    let average = scale(*sum, 1.0 / count);
                    *p = add(*p, scale(sub(average, *p), step));
                }
            });
        }
    }
}

fn pull_onto(mesh: &mut Mesh, source: &DenseMesh, grid: &Grid, outside: &[bool]) {
    let cell = grid.cell;
    let search = TriangleGrid::new(&source.positions, &source.triangles, cell);
    mesh.positions.par_iter_mut().for_each(|p| {
        let Some(hit) = search.closest(*p, PULL_REACH * cell) else { return };
        let corners = source.triangles[hit.triangle].map(|i| source.positions[i as usize]);
        let surface: Vec3 =
            std::array::from_fn(|k| (0..3).map(|i| corners[i][k] * hit.barycentric[i]).sum());
        if hit.distance == 0.0 {
            return;
        }
        let outwards = scale(sub(*p, surface), 1.0 / hit.distance);
        let behind = sub(surface, scale(outwards, THIN_PROBE * cell));
        let skin = if outside[grid.nearest(behind)] { THIN_SKIN } else { SKIN } * cell;
        if hit.distance > skin {
            *p = add(surface, scale(outwards, skin));
        }
    });
}

fn signed_volume(mesh: &Mesh) -> f32 {
    mesh.triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
            dot(a, cross(b, c))
        })
        .sum()
}
