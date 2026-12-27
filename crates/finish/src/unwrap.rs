//! Cuts the surface into flat pieces (xatlas), joins small ones, and packs them into one square.

use crate::flatten::flat_area;
use crate::merge::{merge, Piece, Vec2};
use crate::mesh::{cross, dot, sub, Mesh, Vec3};
use crate::pack::pack;
use anyhow::{bail, ensure, Result};
use std::collections::HashMap;

/// Texels between pieces, so colours do not bleed when the texture is scaled down.
pub const PADDING: u32 = 4;
/// Smallest distance between unrelated parts of one piece, in texels.
const GAP: f64 = 2.0;

/// How the surface is cut. Higher weights avoid that property more strongly.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Cutting {
    /// Bending inside a piece.
    pub normal_deviation: f32,
    /// Ragged shapes.
    pub roundness: f32,
    /// Crooked outlines.
    pub straightness: f32,
    /// A piece stops growing past this total.
    pub max_cost: f32,
    pub iterations: u32,
}

impl Default for Cutting {
    fn default() -> Self {
        Self { normal_deviation: 1.0, roundness: 0.01, straightness: 1.0, max_cost: 8.0, iterations: 1 }
    }
}

pub struct Unwrapped {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    /// 0 to 1, with v pointing down the image as glTF expects.
    pub uvs: Vec<[f32; 2]>,
    pub triangles: Vec<[u32; 3]>,
    pub chart_count: u32,
    pub width: usize,
    pub height: usize,
}

#[repr(C)]
struct Options {
    resolution: u32,
    padding: u32,
    cutting: Cutting,
}

#[repr(C)]
struct RawResult {
    vertex_count: u32,
    index_count: u32,
    chart_count: u32,
    width: u32,
    height: u32,
    source_vertex: *mut u32,
    chart: *mut i32,
    uv: *mut f32,
    indices: *mut u32,
}

extern "C" {
    fn finish_cut(
        positions: *const f32, normals: *const f32, vertex_count: u32,
        indices: *const u32, index_count: u32,
        options: *const Options, out: *mut RawResult,
    ) -> i32;
    fn finish_unwrap_free(result: *mut RawResult);
}

/// What xatlas hands back, copied into Rust.
struct Atlas {
    source_vertex: Vec<u32>,
    chart: Vec<i32>,
    uv: Vec<[f32; 2]>,
    triangles: Vec<[u32; 3]>,
}

/// Runs one of the native calls and copies its result out before releasing it.
fn collect(call: impl FnOnce(&mut RawResult) -> i32) -> Result<Atlas> {
    // SAFETY: all-zero is a valid empty result; on success the native side has filled every
    // array with the counts it reports, and they are not used after being released.
    unsafe {
        let mut raw = std::mem::zeroed::<RawResult>();
        match call(&mut raw) {
            0 => {}
            1 => bail!("the unwrapper refused the mesh"),
            _ => bail!("the UV pieces did not fit on one texture"),
        }
        let vertices = raw.vertex_count as usize;
        let uv = std::slice::from_raw_parts(raw.uv, vertices * 2);
        let indices = std::slice::from_raw_parts(raw.indices, raw.index_count as usize);
        let atlas = Atlas {
            source_vertex: std::slice::from_raw_parts(raw.source_vertex, vertices).to_vec(),
            chart: std::slice::from_raw_parts(raw.chart, vertices).to_vec(),
            uv: uv.chunks_exact(2).map(|c| [c[0], c[1]]).collect(),
            triangles: indices.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect(),
        };
        finish_unwrap_free(&mut raw);
        Ok(atlas)
    }
}

pub fn unwrap(mesh: &Mesh, resolution: u32) -> Result<Unwrapped> {
    let pieces = cut(mesh, Cutting::default())?;
    let texel = (mesh_area(mesh) as f64).sqrt() / resolution as f64;
    let pieces = pieces.into_iter().flat_map(|p| if p.has_one_outside() { vec![p] } else { shatter(mesh, &p) }).collect();
    let pieces = merge(mesh, pieces, GAP * texel);
    let placed = pack(&pieces, resolution, PADDING)?;
    Ok(assemble(mesh, &pieces, &placed, resolution))
}

/// Breaks a piece into its triangles. xatlas sometimes hands over a piece that covers itself;
/// joining puts the triangles back together, checking every step.
fn shatter(mesh: &Mesh, piece: &Piece) -> Vec<Piece> {
    piece
        .faces
        .iter()
        .map(|&face| {
            let corners = mesh.triangles[face as usize];
            let uv = crate::flatten::at_rest(corners.map(|i| mesh.positions[i as usize]));
            Piece::new(vec![face], vec![[0, 1, 2]], corners.to_vec(), uv.to_vec())
        })
        .collect()
}

fn mesh_area(mesh: &Mesh) -> f32 {
    mesh.triangles.iter().map(|t| area(t.map(|i| mesh.positions[i as usize]))).sum()
}

fn area([a, b, c]: [Vec3; 3]) -> f32 {
    let n = cross(sub(b, a), sub(c, a));
    dot(n, n).sqrt() / 2.0
}

/// First cut: many small pieces, each laid flat at the mesh's own scale.
pub fn cut(mesh: &Mesh, cutting: Cutting) -> Result<Vec<Piece>> {
    /// The cutter also packs, although only the shapes of the pieces are used.
    const ROUGH_RESOLUTION: u32 = 1024;
    ensure!(!mesh.triangles.is_empty(), "nothing to unwrap");
    let normals = mesh.vertex_normals();
    let options = Options { resolution: ROUGH_RESOLUTION, padding: 0, cutting };
    // SAFETY: the pointers cover the counts passed with them and outlive the call.
    let atlas = collect(|out| unsafe {
        finish_cut(
            mesh.positions.as_flattened().as_ptr(), normals.as_flattened().as_ptr(), mesh.positions.len() as u32,
            mesh.triangles.as_flattened().as_ptr(), mesh.triangles.len() as u32 * 3,
            &options, out,
        )
    })?;

    let mut groups: HashMap<(i32, usize), Vec<u32>> = HashMap::new();
    for (face, t) in atlas.triangles.iter().enumerate() {
        let chart = atlas.chart[t[0] as usize];
        // Triangles xatlas gave up on become pieces of their own.
        groups.entry((chart, if chart < 0 { face } else { 0 })).or_default().push(face as u32);
    }
    let mut groups: Vec<_> = groups.into_iter().collect();
    groups.sort_by_key(|(key, _)| *key);
    Ok(groups.into_iter().map(|((chart, _), faces)| piece(mesh, &atlas, chart, faces)).collect())
}

fn piece(mesh: &Mesh, atlas: &Atlas, chart: i32, faces: Vec<u32>) -> Piece {
    let mut local: HashMap<u32, u32> = HashMap::new();
    let (mut vertices, mut uv): (Vec<u32>, Vec<Vec2>) = (vec![], vec![]);
    let triangles: Vec<[u32; 3]> = faces
        .iter()
        .map(|&f| {
            atlas.triangles[f as usize].map(|v| {
                *local.entry(v).or_insert_with(|| {
                    vertices.push(atlas.source_vertex[v as usize]);
                    uv.push(atlas.uv[v as usize].map(|c| c as f64));
                    vertices.len() as u32 - 1
                })
            })
        })
        .collect();
    let corners = |t: &[u32; 3]| t.map(|i| mesh.positions[vertices[i as usize] as usize]);
    if chart < 0 {
        uv = crate::flatten::at_rest(corners(&triangles[0])).to_vec();
    }
    // Packing may have resized the piece or turned it over; undo both.
    let real: f64 = triangles.iter().map(|t| area(corners(t)) as f64).sum();
    let flat: f64 = triangles.iter().map(|t| flat_area(t.map(|i| uv[i as usize]))).sum();
    let size = (real / flat.abs().max(1e-12)).sqrt();
    let turn = if flat < 0.0 { -size } else { size };
    uv.iter_mut().for_each(|c| *c = [c[0] * turn, c[1] * size]);
    Piece::new(faces, triangles, vertices, uv)
}

fn assemble(mesh: &Mesh, pieces: &[Piece], placed: &[Vec<Vec2>], resolution: u32) -> Unwrapped {
    let normals = mesh.vertex_normals();
    let sources = || pieces.iter().flat_map(|p| &p.vertices).map(|&v| v as usize);
    let mut triangles = vec![];
    let mut first = 0;
    for piece in pieces {
        triangles.extend(piece.triangles.iter().map(|t| t.map(|i| i + first)));
        first += piece.vertices.len() as u32;
    }
    Unwrapped {
        positions: sources().map(|v| mesh.positions[v]).collect(),
        normals: sources().map(|v| normals[v]).collect(),
        uvs: placed.iter().flatten().map(|uv| uv.map(|c| c as f32)).collect(),
        triangles,
        chart_count: pieces.len() as u32,
        width: resolution as usize,
        height: resolution as usize,
    }
}