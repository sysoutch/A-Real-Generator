//! Lays triangles flat while keeping their shape and size
//! ("as rigid as possible", Liu et al., A Local/Global Approach to Mesh Parameterization).

use crate::merge::Vec2;
use crate::mesh::{cross, dot, sub, Vec3};

const ROUNDS: usize = 12;
const SOLVER_STEPS: usize = 40;
/// Limits on how strongly an edge pulls; needle-thin triangles would otherwise dominate.
const WEIGHTS: (f64, f64) = (0.05, 10.0);
/// Height over length below which a triangle is a line whose stretch means nothing.
const NEEDLE: f64 = 1e-3;

/// The triangle's own shape in the plane: first corner at the origin, second on the x axis.
pub fn at_rest([a, b, c]: [Vec3; 3]) -> [Vec2; 3] {
    let (ab, ac) = (sub(b, a), sub(c, a));
    let length = (dot(ab, ab) as f64).sqrt().max(1e-12);
    let n = cross(ab, ac);
    [[0.0, 0.0], [length, 0.0], [dot(ab, ac) as f64 / length, (dot(n, n) as f64).sqrt() / length]]
}

/// Largest growth or shrinkage in any direction, 1 when unchanged. Infinite if flipped.
pub fn stretch(corners: [Vec3; 3], uv: [Vec2; 3]) -> f64 {
    let rest = at_rest(corners);
    let (length, x, y) = (rest[1][0], rest[2][0], rest[2][1]);
    let (p, q) = (minus(uv[1], uv[0]), minus(uv[2], uv[0]));
    let area = p[0] * q[1] - p[1] * q[0];
    if y < NEEDLE * length.max(x.abs()) {
        return if area >= -1e-9 { 1.0 } else { f64::INFINITY };
    }
    if area <= 0.0 {
        return f64::INFINITY;
    }
    // Columns of the map from the resting shape to the flat one, and its singular values.
    let u = [p[0] / length, p[1] / length];
    let v = [(q[0] - u[0] * x) / y, (q[1] - u[1] * x) / y];
    let sum = u[0] * u[0] + u[1] * u[1] + v[0] * v[0] + v[1] * v[1];
    let product = u[0] * v[1] - u[1] * v[0];
    let spread = (sum * sum - 4.0 * product * product).max(0.0).sqrt();
    let largest = ((sum + spread) / 2.0).sqrt();
    largest.max(largest / product)
}

/// Moves the free vertices so that every triangle comes as close to its own shape as it can.
pub fn relax(triangles: &[[u32; 3]], positions: &[Vec3], free: &[bool], uv: &mut [Vec2]) {
    let shapes: Vec<([Vec2; 3], [f64; 3])> = triangles
        .iter()
        .map(|t| {
            let rest = at_rest(t.map(|i| positions[i as usize]));
            // Edge k runs from corner k to k + 1; its weight is the cotangent opposite it.
            let weights = std::array::from_fn(|k| {
                let (o, a, b) = (rest[(k + 2) % 3], rest[k], rest[(k + 1) % 3]);
                let (a, b) = (minus(a, o), minus(b, o));
                let area = (a[0] * b[1] - a[1] * b[0]).abs().max(1e-14);
                ((a[0] * b[0] + a[1] * b[1]) / area).clamp(WEIGHTS.0, WEIGHTS.1)
            });
            (rest, weights)
        })
        .collect();

    // Number only the vertices that move.
    let mut slot = vec![usize::MAX; uv.len()];
    let mut moving = vec![];
    for &i in triangles.iter().flatten() {
        if free[i as usize] && slot[i as usize] == usize::MAX {
            slot[i as usize] = moving.len();
            moving.push(i as usize);
        }
    }
    let mut edges = vec![];
    let mut diagonal = vec![0.0; moving.len()];
    for (t, (_, weights)) in triangles.iter().zip(&shapes) {
        for k in 0..3 {
            let (a, b) = (slot[t[k] as usize], slot[t[(k + 1) % 3] as usize]);
            for s in [a, b] {
                if s != usize::MAX {
                    diagonal[s] += weights[k];
                }
            }
            if a != usize::MAX && b != usize::MAX {
                edges.push((a, b, weights[k]));
            }
        }
    }

    for _ in 0..ROUNDS {
        // How far each moving vertex is pulled by the turned resting shapes around it.
        let mut pull = vec![[0.0; 2]; moving.len()];
        for (t, (rest, weights)) in triangles.iter().zip(&shapes) {
            let edge = |k: usize| {
                let next = (k + 1) % 3;
                (minus(rest[next], rest[k]), minus(uv[t[next] as usize], uv[t[k] as usize]))
            };
            let (mut along, mut across) = (0.0, 0.0);
            for k in 0..3 {
                let (r, now) = edge(k);
                along += weights[k] * (r[0] * now[0] + r[1] * now[1]);
                across += weights[k] * (r[0] * now[1] - r[1] * now[0]);
            }
            let (sin, cos) = across.atan2(along).sin_cos();
            for k in 0..3 {
                let (r, now) = edge(k);
                let wanted = [cos * r[0] - sin * r[1], sin * r[0] + cos * r[1]];
                for axis in 0..2 {
                    let force = weights[k] * (now[axis] - wanted[axis]);
                    for (corner, sign) in [(k, 1.0), ((k + 1) % 3, -1.0)] {
                        let s = slot[t[corner] as usize];
                        if s != usize::MAX {
                            pull[s][axis] += sign * force;
                        }
                    }
                }
            }
        }
        let step = solve(&edges, &diagonal, &pull);
        for (&i, s) in moving.iter().zip(&step) {
            uv[i] = [uv[i][0] + s[0], uv[i][1] + s[1]];
        }
    }
}

/// Conjugate gradients on the weighted graph; both axes at once.
fn solve(edges: &[(usize, usize, f64)], diagonal: &[f64], target: &[Vec2]) -> Vec<Vec2> {
    let n = diagonal.len();
    let mut x = vec![[0.0; 2]; n];
    let mut r = target.to_vec();
    let scaled = |r: &[Vec2]| -> Vec<Vec2> {
        r.iter().zip(diagonal).map(|(r, d)| [r[0] / d, r[1] / d]).collect()
    };
    let product = |a: &[Vec2], b: &[Vec2]| {
        a.iter().zip(b).fold([0.0; 2], |s, (a, b)| [s[0] + a[0] * b[0], s[1] + a[1] * b[1]])
    };
    let mut z = scaled(&r);
    let mut p = z.clone();
    let mut rz = product(&r, &z);
    let enough = [rz[0] * 1e-10, rz[1] * 1e-10];
    for _ in 0..SOLVER_STEPS {
        if rz[0] <= enough[0] && rz[1] <= enough[1] {
            break;
        }
        let mut ap: Vec<Vec2> = p.iter().zip(diagonal).map(|(p, d)| [p[0] * d, p[1] * d]).collect();
        for &(a, b, w) in edges {
            for k in 0..2 {
                ap[a][k] -= w * p[b][k];
                ap[b][k] -= w * p[a][k];
            }
        }
        let pap = product(&p, &ap);
        let alpha: Vec2 = std::array::from_fn(|k| if pap[k] > 1e-30 { rz[k] / pap[k] } else { 0.0 });
        for i in 0..n {
            for k in 0..2 {
                x[i][k] += alpha[k] * p[i][k];
                r[i][k] -= alpha[k] * ap[i][k];
            }
        }
        z = scaled(&r);
        let next = product(&r, &z);
        let beta: Vec2 = std::array::from_fn(|k| if rz[k] > 1e-30 { next[k] / rz[k] } else { 0.0 });
        for i in 0..n {
            p[i] = [z[i][0] + beta[0] * p[i][0], z[i][1] + beta[1] * p[i][1]];
        }
        rz = next;
    }
    x
}

/// Positive when the corners run anticlockwise.
pub fn flat_area([a, b, c]: [Vec2; 3]) -> f64 {
    let (p, q) = (minus(b, a), minus(c, a));
    (p[0] * q[1] - p[1] * q[0]) / 2.0
}

fn minus(a: Vec2, b: Vec2) -> Vec2 {
    [a[0] - b[0], a[1] - b[1]]
}
