//! Cuts the surface into flat pieces and packs them into one square (xatlas).

use crate::mesh::{Mesh, Vec3};
use anyhow::{bail, ensure, Result};

/// Texels between pieces, so colours do not bleed when the texture is scaled down.
pub const PADDING: u32 = 4;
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
    uv: *mut f32,
    indices: *mut u32,
}

extern "C" {
    fn finish_unwrap(
        positions: *const f32, normals: *const f32, vertex_count: u32,
        indices: *const u32, index_count: u32,
        options: *const Options, out: *mut RawResult,
    ) -> i32;
    fn finish_unwrap_free(result: *mut RawResult);
}

pub fn unwrap(mesh: &Mesh, resolution: u32) -> Result<Unwrapped> {
    unwrap_with(mesh, resolution, Cutting::default())
}

pub fn unwrap_with(mesh: &Mesh, resolution: u32, cutting: Cutting) -> Result<Unwrapped> {
    ensure!(!mesh.triangles.is_empty(), "nothing to unwrap");
    let normals = mesh.vertex_normals();
    let options = Options { resolution, padding: PADDING, cutting };
    // SAFETY: the pointers cover the counts passed with them and outlive the call;
    // the result is copied out before its memory is released.
    unsafe {
        let mut raw = std::mem::zeroed::<RawResult>();
        let status = finish_unwrap(
            mesh.positions.as_flattened().as_ptr(),
            normals.as_flattened().as_ptr(),
            mesh.positions.len() as u32,
            mesh.triangles.as_flattened().as_ptr(),
            mesh.triangles.len() as u32 * 3,
            &options,
            &mut raw,
        );
        match status {
            0 => {}
            1 => bail!("the unwrapper refused the mesh"),
            _ => bail!("the UV pieces did not fit on one texture"),
        }
        let vertices = raw.vertex_count as usize;
        let sources = std::slice::from_raw_parts(raw.source_vertex, vertices);
        let uv = std::slice::from_raw_parts(raw.uv, vertices * 2);
        let indices = std::slice::from_raw_parts(raw.indices, raw.index_count as usize);
        let (width, height) = (raw.width as f32, raw.height as f32);
        let result = Unwrapped {
            positions: sources.iter().map(|&i| mesh.positions[i as usize]).collect(),
            normals: sources.iter().map(|&i| normals[i as usize]).collect(),
            uvs: uv.chunks_exact(2).map(|c| [c[0] / width, c[1] / height]).collect(),
            triangles: indices.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect(),
            chart_count: raw.chart_count,
            width: raw.width as usize,
            height: raw.height as usize,
        };
        finish_unwrap_free(&mut raw);
        Ok(result)
    }
}
