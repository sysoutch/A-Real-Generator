//! Joins neighbouring UV pieces, so the map has fewer and bigger ones.
//!
//! xatlas starts a new piece at every fold, which leaves hundreds of slivers. Here the
//! smallest piece is repeatedly laid against a neighbour and both are relaxed around the
//! new joint. The joint stays only if nothing flips, overlaps or stretches too far.

use crate::flatten::{relax, stretch};
use crate::mesh::{dot, sub, Mesh, Vec3};
use rayon::prelude::*;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

pub type Vec2 = [f64; 2];

/// Most a triangle may grow or shrink in any direction when pieces are joined.
const MAX_STRETCH: f64 = 1.8;
/// How far the relaxing reaches into the bigger piece, in triangles from the joint.
const RELAX_RINGS: usize = 4;

/// Triangles laid flat, in the mesh's own units. A mesh vertex may appear twice, on both
/// sides of a cut.
#[derive(Clone)]
pub struct Piece {
    /// Mesh triangle behind each entry of `triangles`.
    pub faces: Vec<u32>,
    pub triangles: Vec<[u32; 3]>,
    /// Mesh vertex behind each local vertex.
    pub vertices: Vec<u32>,
    pub uv: Vec<Vec2>,
    /// Outline edges, in the direction their triangle uses them.
    outline: Vec<[u32; 2]>,
}

impl Piece {
    pub fn new(faces: Vec<u32>, triangles: Vec<[u32; 3]>, vertices: Vec<u32>, uv: Vec<Vec2>) -> Self {
        let mut uses: HashMap<(u32, u32), u32> = HashMap::with_capacity(triangles.len() * 2);
        let edges = || triangles.iter().flat_map(|t| [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]]);
        for [a, b] in edges() {
            *uses.entry((a.min(b), a.max(b))).or_default() += 1;
        }
        let outline = edges().filter(|&[a, b]| uses[&(a.min(b), a.max(b))] == 1).collect();
        Self { faces, triangles, vertices, uv, outline }
    }

    /// Around the outside the outline runs anticlockwise, around holes clockwise. Relaxing can
    /// turn a small hole inside out; it then runs like an outside, and the piece covers itself
    /// although no edges cross.
    pub fn has_one_outside(&self) -> bool {
        let mut next: HashMap<u32, Vec<u32>> = HashMap::new();
        for &[a, b] in &self.outline {
            next.entry(a).or_default().push(b);
        }
        let mut outsides = 0;
        for &[start, _] in &self.outline {
            let (mut at, mut area) = (start, 0.0);
            while let Some(to) = next.get_mut(&at).and_then(Vec::pop) {
                let (a, b) = (self.uv[at as usize], self.uv[to as usize]);
                area += a[0] * b[1] - a[1] * b[0];
                at = to;
            }
            outsides += (area > 0.0) as u32;
        }
        outsides == 1
    }
}

/// Which mesh triangles touch each edge.
type EdgeFaces = HashMap<(u32, u32), Vec<u32>>;

struct Joiner<'a> {
    mesh: &'a Mesh,
    edge_faces: EdgeFaces,
    /// Unrelated parts of one piece must stay this far apart, or their colours mix.
    gap: f64,
}

/// `gap` is the smallest distance allowed between unrelated parts, in the mesh's units.
pub fn merge(mesh: &Mesh, pieces: Vec<Piece>, gap: f64) -> Vec<Piece> {
    let mut edge_faces = EdgeFaces::new();
    for (i, t) in mesh.triangles.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            edge_faces.entry((a.min(b), a.max(b))).or_default().push(i as u32);
        }
    }
    let joiner = Joiner { mesh, edge_faces, gap };

    let mut owner = vec![0u32; mesh.triangles.len()];
    let mut smallest_first = BinaryHeap::new();
    for (id, piece) in pieces.iter().enumerate() {
        piece.faces.iter().for_each(|&f| owner[f as usize] = id as u32);
        smallest_first.push(Reverse((piece.faces.len(), id as u32)));
    }
    let mut pieces: Vec<Option<Piece>> = pieces.into_iter().map(Some).collect();
    let mut refused: HashSet<(u32, u32)> = HashSet::new();

    while let Some(Reverse((_, id))) = smallest_first.pop() {
        let Some(piece) = &pieces[id as usize] else { continue };
        let pair = |other: u32| (id.min(other), id.max(other));
        let mut neighbours = joiner.neighbours(piece, id, &owner);
        neighbours.retain(|&n| !refused.contains(&pair(n)));
        let joined = neighbours.par_iter().find_map_first(|&n| {
            let other = pieces[n as usize].as_ref()?;
            let (big, small) =
                if other.faces.len() >= piece.faces.len() { (other, piece) } else { (piece, other) };
            joiner.join(big, small).map(|p| (n, p))
        });
        let Some((other, joined)) = joined else {
            refused.extend(neighbours.into_iter().map(pair));
            continue;
        };
        let new_id = pieces.len() as u32;
        joined.faces.iter().for_each(|&f| owner[f as usize] = new_id);
        smallest_first.push(Reverse((joined.faces.len(), new_id)));
        pieces[id as usize] = None;
        pieces[other as usize] = None;
        pieces.push(Some(joined));
    }
    pieces.into_iter().flatten().collect()
}

/// An outline edge two pieces share, as local vertices of each.
struct Shared {
    big: [u32; 2],
    small: [u32; 2],
    length: f32,
}

impl Joiner<'_> {
    fn position(&self, piece: &Piece, local: u32) -> Vec3 {
        self.mesh.positions[piece.vertices[local as usize] as usize]
    }

    /// Pieces that share an outline edge with this one, longest shared outline first.
    fn neighbours(&self, piece: &Piece, id: u32, owner: &[u32]) -> Vec<u32> {
        let mut shared: HashMap<u32, f32> = HashMap::new();
        for &[a, b] in &piece.outline {
            let (u, v) = (piece.vertices[a as usize], piece.vertices[b as usize]);
            let faces = &self.edge_faces[&(u.min(v), u.max(v))];
            if faces.len() != 2 {
                continue;
            }
            for other in faces.iter().map(|&f| owner[f as usize]).filter(|&o| o != id) {
                *shared.entry(other).or_default() +=
                    distance(self.position(piece, a), self.position(piece, b));
            }
        }
        let mut list: Vec<(u32, f32)> = shared.into_iter().collect();
        list.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        list.into_iter().map(|(other, _)| other).collect()
    }

    fn join(&self, big: &Piece, small: &Piece) -> Option<Piece> {
        let joint = self.longest_shared_run(big, small)?;
        let mut to_big: HashMap<u32, u32> = HashMap::new();
        let mut taken: HashMap<u32, u32> = HashMap::new();
        for edge in &joint {
            for k in 0..2 {
                let (s, b) = (edge.small[k], edge.big[k]);
                if *to_big.entry(s).or_insert(b) != b || *taken.entry(b).or_insert(s) != s {
                    return None;
                }
            }
        }

        // The small piece moves over; vertices on the joint become the big piece's.
        let place = rigid_fit(to_big.iter().map(|(&s, &b)| (small.uv[s as usize], big.uv[b as usize])));
        let (mut vertices, mut uv) = (big.vertices.clone(), big.uv.clone());
        let mut free = vec![false; vertices.len()];
        to_big.values().for_each(|&b| free[b as usize] = true);
        spread(&mut free, &big.triangles, RELAX_RINGS);
        let mut new_index = Vec::with_capacity(small.vertices.len());
        for (s, &vertex) in small.vertices.iter().enumerate() {
            new_index.push(to_big.get(&(s as u32)).copied().unwrap_or(vertices.len() as u32));
            if !to_big.contains_key(&(s as u32)) {
                vertices.push(vertex);
                uv.push(place(small.uv[s]));
                free.push(true);
            }
        }

        let faces = big.faces.iter().chain(&small.faces).copied().collect();
        let mut triangles = big.triangles.clone();
        triangles.extend(small.triangles.iter().map(|t| t.map(|i| new_index[i as usize])));
        let mut joined = Piece::new(faces, triangles, vertices, uv);
        if joined.outline.is_empty() {
            return None; // a closed surface cannot be laid flat
        }

        let moving: Vec<[u32; 3]> =
            joined.triangles.iter().filter(|t| t.iter().any(|&i| free[i as usize])).copied().collect();
        let positions: Vec<Vec3> =
            joined.vertices.iter().map(|&v| self.mesh.positions[v as usize]).collect();
        relax(&moving, &positions, &free, &mut joined.uv);
        let sound = moving
            .iter()
            .all(|t| stretch(t.map(|i| positions[i as usize]), t.map(|i| joined.uv[i as usize])) <= MAX_STRETCH);
        (sound && joined.has_one_outside() && !self.outline_collides(&joined, &positions, &free)).then_some(joined)
    }

    /// The longest unbroken run of shared outline. Joining along one run only keeps the
    /// piece free of holes; other shared edges, as on a tube, stay cut.
    fn longest_shared_run(&self, big: &Piece, small: &Piece) -> Option<Vec<Shared>> {
        let by_vertices: HashMap<(u32, u32), [u32; 2]> = small
            .outline
            .iter()
            .map(|&[a, b]| ((small.vertices[a as usize], small.vertices[b as usize]), [a, b]))
            .collect();
        let mut shared: Vec<Option<Shared>> = vec![];
        let mut starts: HashMap<(u32, u32), usize> = HashMap::new();
        for &[a, b] in &big.outline {
            let (u, v) = (big.vertices[a as usize], big.vertices[b as usize]);
            // Neighbouring triangles use their common edge in opposite directions.
            let Some(&[sv, su]) = by_vertices.get(&(v, u)) else { continue };
            if self.edge_faces[&(u.min(v), u.max(v))].len() != 2 {
                continue;
            }
            starts.insert((a, su), shared.len());
            let length = distance(self.position(big, a), self.position(big, b));
            shared.push(Some(Shared { big: [a, b], small: [su, sv], length }));
        }
        let ends: HashSet<(u32, u32)> =
            shared.iter().flatten().map(|s| (s.big[1], s.small[1])).collect();
        // Open runs first, from their beginning; what is left afterwards are closed loops.
        let mut order: Vec<usize> = (0..shared.len()).collect();
        order.sort_by_key(|&i| shared[i].as_ref().map(|s| ends.contains(&(s.big[0], s.small[0]))));
        let mut best: (f32, Vec<Shared>) = (0.0, vec![]);
        for first in order {
            let mut run = vec![];
            let mut at = Some(first);
            while let Some(edge) = at.and_then(|i| shared[i].take()) {
                at = starts.get(&(edge.big[1], edge.small[1])).copied();
                run.push(edge);
            }
            let length = run.iter().map(|e| e.length).sum();
            if length > best.0 {
                best = (length, run);
            }
        }
        (!best.1.is_empty()).then_some(best.1)
    }

    /// Whether the moved part of the outline crosses or nearly touches another part.
    fn outline_collides(&self, piece: &Piece, positions: &[Vec3], free: &[bool]) -> bool {
        let at = |i: u32| piece.uv[i as usize];
        let is_moving = |e: &[u32; 2]| free[e[0] as usize] || free[e[1] as usize];
        piece.outline.iter().filter(|e| is_moving(e)).any(|e| {
            let (a, b) = (at(e[0]), at(e[1]));
            let lo = [a[0].min(b[0]) - self.gap, a[1].min(b[1]) - self.gap];
            let hi = [a[0].max(b[0]) + self.gap, a[1].max(b[1]) + self.gap];
            piece.outline.iter().any(|f| {
                let (c, d) = (at(f[0]), at(f[1]));
                if c[0].min(d[0]) > hi[0] || c[0].max(d[0]) < lo[0] || c[1].min(d[1]) > hi[1] || c[1].max(d[1]) < lo[1] {
                    return false;
                }
                if e.iter().any(|v| f.contains(v)) {
                    return false;
                }
                if cross_over(a, b, c, d) {
                    return true;
                }
                // Both sides of a cut, or a corner, may come close: they look alike there.
                let apart = [e[0], e[1]].iter().flat_map(|&i| f.iter().map(move |&j| (i, j)))
                    .map(|(i, j)| distance(positions[i as usize], positions[j as usize]) as f64)
                    .fold(f64::MAX, f64::min);
                apart > 4.0 * self.gap && segment_distance(a, b, c, d) < self.gap
            })
        })
    }
}

fn distance(a: Vec3, b: Vec3) -> f32 {
    let d = sub(a, b);
    dot(d, d).sqrt()
}

/// The rotation and shift that best carry the first points onto the second.
fn rigid_fit(pairs: impl Iterator<Item = (Vec2, Vec2)>) -> impl Fn(Vec2) -> Vec2 {
    let pairs: Vec<(Vec2, Vec2)> = pairs.collect();
    let count = pairs.len() as f64;
    let middle = |pick: fn(&(Vec2, Vec2)) -> Vec2| -> Vec2 {
        std::array::from_fn(|k| pairs.iter().map(|p| pick(p)[k]).sum::<f64>() / count)
    };
    let (from, to) = (middle(|p| p.0), middle(|p| p.1));
    let (mut along, mut across) = (0.0, 0.0);
    for (p, q) in &pairs {
        let (p, q) = ([p[0] - from[0], p[1] - from[1]], [q[0] - to[0], q[1] - to[1]]);
        along += p[0] * q[0] + p[1] * q[1];
        across += p[0] * q[1] - p[1] * q[0];
    }
    let (sin, cos) = across.atan2(along).sin_cos();
    move |p| {
        let p = [p[0] - from[0], p[1] - from[1]];
        [to[0] + cos * p[0] - sin * p[1], to[1] + sin * p[0] + cos * p[1]]
    }
}

/// Grows a set of vertices by whole rings of triangles.
fn spread(chosen: &mut [bool], triangles: &[[u32; 3]], rings: usize) {
    for _ in 0..rings {
        let touched: Vec<[u32; 3]> =
            triangles.iter().filter(|t| t.iter().any(|&i| chosen[i as usize])).copied().collect();
        touched.iter().flatten().for_each(|&i| chosen[i as usize] = true);
    }
}

fn side(a: Vec2, b: Vec2, p: Vec2) -> f64 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

fn cross_over(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
}

/// Distance between two segments that do not cross.
fn segment_distance(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> f64 {
    let point = |p: Vec2, a: Vec2, b: Vec2| {
        let (ab, ap) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
        let length = ab[0] * ab[0] + ab[1] * ab[1];
        let t = if length > 0.0 { ((ap[0] * ab[0] + ap[1] * ab[1]) / length).clamp(0.0, 1.0) } else { 0.0 };
        (ap[0] - t * ab[0]).hypot(ap[1] - t * ab[1])
    };
    point(a, c, d).min(point(b, c, d)).min(point(c, a, b)).min(point(d, a, b))
}
