//! Small meshes the tests share.
#![allow(dead_code)]

pub mod inside_out;
pub mod uv_check;

use finish::mesh::{DenseMesh, Mesh};
use std::collections::HashMap;

/// Red, not metallic, roughness 0.6: a whole number (153) in 8 bits, so rounding cannot flip it.
pub const RED: [f32; 6] = [1.0, 0.0, 0.0, 0.0, 0.6, 1.0];

/// A cube of side 1 around the origin as loose triangles (no shared corners),
/// with an extra sheet hidden inside, like the engine's torn double walls.
pub fn torn_box() -> DenseMesh {
    let c = |i: usize| {
        let axis = |bit: usize| if i & bit == 0 { -0.5 } else { 0.5 };
        [axis(1), axis(2), axis(4)]
    };
    let faces = [
        [0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4],
        [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5],
    ];
    let mut quads: Vec<[[f32; 3]; 4]> = faces.iter().map(|f| f.map(c)).collect();
    quads.push([[-0.2, -0.2, 0.0], [0.2, -0.2, 0.0], [0.2, 0.2, 0.0], [-0.2, 0.2, 0.0]]);

    let mut mesh = DenseMesh { positions: vec![], colors: vec![], triangles: vec![] };
    for q in quads {
        for corners in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
            let first = mesh.positions.len() as u32;
            mesh.positions.extend(corners);
            mesh.colors.extend([RED; 3]);
            mesh.triangles.push([first, first + 1, first + 2]);
        }
    }
    mesh
}

/// True when every edge belongs to exactly two triangles.
pub fn is_closed(mesh: &Mesh) -> bool {
    !mesh.triangles.is_empty() && bad_edges(mesh) == 0
}

/// Random slivers in a box: they pass close to each other in every way possible.
pub fn tangle() -> DenseMesh {
    let mut state = 7u32;
    let mut next = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 8) as f32 / (1u32 << 24) as f32
    };
    let mut mesh = DenseMesh { positions: vec![], colors: vec![], triangles: vec![] };
    for _ in 0..150 {
        let centre: [f32; 3] = std::array::from_fn(|_| next());
        let first = mesh.positions.len() as u32;
        for _ in 0..3 {
            mesh.positions.push(centre.map(|c| c + 0.3 * (next() - 0.5)));
            mesh.colors.push(RED);
        }
        mesh.triangles.push([first, first + 1, first + 2]);
    }
    mesh
}

/// Edges that do not belong to exactly two triangles.
pub fn bad_edges(mesh: &Mesh) -> usize {
    let mut edges: HashMap<(u32, u32), u32> = HashMap::new();
    for t in &mesh.triangles {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            *edges.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    edges.values().filter(|&&n| n != 2).count()
}

/// A gently curved sheet without thickness, like a page: x and y from -0.5 to 0.5.
pub fn page() -> DenseMesh {
    const STEPS: usize = 60;
    let mut mesh = DenseMesh { positions: vec![], colors: vec![], triangles: vec![] };
    for y in 0..=STEPS {
        for x in 0..=STEPS {
            let (u, v) = (x as f32 / STEPS as f32 - 0.5, y as f32 / STEPS as f32 - 0.5);
            // Tilted, so that no side lines up with the rebuilding grid.
            mesh.positions.push([u + 0.3 * v, v - 0.3 * u, 0.4 * u + 0.1 * (4.0 * u + 1.5 * v).sin()]);
            mesh.colors.push(RED);
        }
    }
    for y in 0..STEPS {
        for x in 0..STEPS {
            let a = (y * (STEPS + 1) + x) as u32;
            let b = a + STEPS as u32 + 1;
            mesh.triangles.extend([[a, a + 1, b + 1], [a, b + 1, b]]);
        }
    }
    mesh
}
