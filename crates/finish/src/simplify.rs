//! Reduces a closed mesh to a triangle budget without tearing it.

use crate::mesh::Mesh;
use meshopt::{SimplifyOptions, VertexDataAdapter};

/// Largest allowed deviation, as a share of the model's size.
const MAX_ERROR: f32 = 0.05;
const NO_VERTEX: u32 = u32::MAX;

pub fn to_triangle_count(mesh: &Mesh, target: usize) -> Mesh {
    if mesh.triangles.len() <= target {
        return mesh.clone();
    }
    let bytes = meshopt::typed_to_bytes(&mesh.positions);
    let vertices = VertexDataAdapter::new(bytes, std::mem::size_of::<[f32; 3]>(), 0)
        .expect("positions are tightly packed");
    let indices = meshopt::simplify(
        mesh.triangles.as_flattened(),
        &vertices,
        target * 3,
        MAX_ERROR,
        SimplifyOptions::None,
        None,
    );
    keep_used_vertices(mesh, &indices)
}

fn keep_used_vertices(mesh: &Mesh, indices: &[u32]) -> Mesh {
    let mut new_index = vec![NO_VERTEX; mesh.positions.len()];
    let mut positions = Vec::new();
    let mut renumber = |old: u32| {
        let slot = &mut new_index[old as usize];
        if *slot == NO_VERTEX {
            *slot = positions.len() as u32;
            positions.push(mesh.positions[old as usize]);
        }
        *slot
    };
    let triangles =
        indices.chunks_exact(3).map(|t| [renumber(t[0]), renumber(t[1]), renumber(t[2])]).collect();
    Mesh { positions, triangles }
}
