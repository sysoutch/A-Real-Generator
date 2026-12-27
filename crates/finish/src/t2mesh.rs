//! Reads the engine's saved mesh: magic, vertex and triangle counts, then
//! positions, normals, materials and triangle corners, all little-endian.

use crate::mesh::DenseMesh;
use anyhow::{ensure, Context, Result};

const MAGIC: &[u8] = b"T2MESH03";

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8]> {
        ensure!(self.0.len() >= count, "the mesh file is cut off");
        let (head, rest) = self.0.split_at(count);
        self.0 = rest;
        Ok(head)
    }
    fn count(&mut self) -> Result<usize> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into()?) as usize)
    }
    fn rows<const N: usize>(&mut self, rows: usize) -> Result<Vec<[f32; N]>> {
        let bytes = self.take(rows * N * 4)?;
        Ok(bytes.chunks_exact(N * 4).map(|row| std::array::from_fn(|k| f32::from_bits(word(row, k)))).collect())
    }
}

fn word(row: &[u8], k: usize) -> u32 {
    u32::from_le_bytes([row[4 * k], row[4 * k + 1], row[4 * k + 2], row[4 * k + 3]])
}

pub fn parse(bytes: &[u8]) -> Result<DenseMesh> {
    let mut reader = Reader(bytes);
    ensure!(reader.take(MAGIC.len()).ok() == Some(MAGIC), "not a textured engine mesh");
    let vertices = reader.count().context("vertex count")?;
    let triangles = reader.count().context("triangle count")?;
    let positions = reader.rows::<3>(vertices)?;
    reader.rows::<3>(vertices)?; // normals: recomputed on the rebuilt surface
    let colors = reader.rows::<6>(vertices)?;
    let triangles: Vec<[u32; 3]> = reader
        .take(triangles * 12)?
        .chunks_exact(12)
        .map(|row| std::array::from_fn(|k| word(row, k)))
        .collect();
    ensure!(!triangles.is_empty(), "the mesh has no triangles");
    ensure!(triangles.iter().flatten().all(|&i| (i as usize) < vertices), "a triangle points past the last vertex");
    ensure!(positions.iter().flatten().all(|v| v.is_finite()), "the mesh has invalid positions");
    Ok(DenseMesh { positions, colors, triangles })
}
