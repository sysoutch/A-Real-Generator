//! Finds places where the inside of a closed surface shows from outside.

use finish::mesh::{bounds, Mesh, Vec3};

/// Looks at the mesh along all six axis directions and returns the share of covered
/// pixels whose nearest surface faces away from the viewer. A sound shell gives 0.
pub fn inside_out_share(mesh: &Mesh, resolution: usize) -> f32 {
    let (lo, hi) = bounds(&mesh.positions);
    let longest = (0..3).map(|k| hi[k] - lo[k]).fold(0.0, f32::max);
    let (mut covered, mut wrong) = (0usize, 0usize);
    for axis in 0..3 {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        // Nearest surface seen from the high end and from the low end of the axis.
        let mut top = vec![(f32::MIN, 0.0f32); resolution * resolution];
        let mut bottom = vec![(f32::MAX, 0.0f32); resolution * resolution];
        let pixel = |p: Vec3, k: usize| (p[k] - lo[k]) / longest * resolution as f32;
        for t in &mesh.triangles {
            let p = t.map(|i| mesh.positions[i as usize]);
            let q = p.map(|p| [pixel(p, u), pixel(p, v)]);
            let area = (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[1][1] - q[0][1]) * (q[2][0] - q[0][0]);
            if area.abs() < 1e-6 {
                continue;
            }
            let range = |k: usize| {
                let from = q.iter().map(|c| c[k]).fold(f32::MAX, f32::min).floor().max(0.0) as usize;
                let to = q.iter().map(|c| c[k]).fold(0.0, f32::max).ceil() as usize;
                from..to.min(resolution)
            };
            for y in range(1) {
                for x in range(0) {
                    let c = [x as f32 + 0.5, y as f32 + 0.5];
                    let side = |a: [f32; 2], b: [f32; 2]| {
                        ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) / area
                    };
                    let w = [side(q[1], q[2]), side(q[2], q[0]), side(q[0], q[1])];
                    if w.iter().any(|&w| w < 0.0) {
                        continue;
                    }
                    let depth = w[0] * p[0][axis] + w[1] * p[1][axis] + w[2] * p[2][axis];
                    let i = y * resolution + x;
                    if depth > top[i].0 {
                        top[i] = (depth, area);
                    }
                    if depth < bottom[i].0 {
                        bottom[i] = (depth, area);
                    }
                }
            }
        }
        for (t, b) in top.iter().zip(&bottom).filter(|(t, _)| t.1 != 0.0) {
            covered += 2;
            wrong += (t.1 < 0.0) as usize + (b.1 > 0.0) as usize;
        }
    }
    wrong as f32 / covered.max(1) as f32
}
