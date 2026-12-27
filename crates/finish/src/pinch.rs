//! Removes spots where two parts of a solid touch only at an edge or a corner.
//!
//! A surface drawn around such a spot pinches: four walls meet in one line, and
//! neither simplifying nor unwrapping can cope. Filling the gap avoids it.

/// The two diagonals of each side of a cube, as corner bits.
const SIDES: [[u8; 2]; 6] = {
    // Corner n sits at x = n & 1, y = n >> 1 & 1, z = n >> 2 & 1.
    [
        [bits(0, 3), bits(1, 2)], [bits(4, 7), bits(5, 6)], // z
        [bits(0, 5), bits(1, 4)], [bits(2, 7), bits(3, 6)], // y
        [bits(0, 6), bits(2, 4)], [bits(1, 7), bits(3, 5)], // x
    ]
};

const fn bits(a: u8, b: u8) -> u8 {
    1 << a | 1 << b
}

/// Corners to choose from when filling a cube, given which corners are solid. 0 means it is fine.
fn candidates(solid: u8) -> u8 {
    for [a, b] in SIDES {
        let side = solid & (a | b);
        if side == a || side == b {
            return (a | b) & !solid;
        }
    }
    if !connected(solid) || !connected(!solid) {
        return !solid;
    }
    0
}

/// Whether the corners hang together along the cube's edges.
fn connected(corners: u8) -> bool {
    let mut reached = corners & corners.wrapping_neg();
    loop {
        let along_x = (reached & 0x55) << 1 | (reached & 0xAA) >> 1;
        let along_y = (reached & 0x33) << 2 | (reached & 0xCC) >> 2;
        let along_z = reached << 4 | reached >> 4;
        let grown = (reached | along_x | along_y | along_z) & corners;
        if grown == reached {
            return reached == corners;
        }
        reached = grown;
    }
}

/// Fills pinches in `field` (negative is solid) by setting nodes to `filled`.
pub fn remove_pinches(field: &mut [f32], size: [usize; 3], filled: f32) {
    use rayon::prelude::*;

    let choices: [u8; 256] = std::array::from_fn(|solid| candidates(solid as u8));
    let row = size[0];
    let layer = size[0] * size[1];
    let corner = |cube: usize, n: usize| cube + (n & 1) + (n >> 1 & 1) * row + (n >> 2 & 1) * layer;
    let choice = |field: &[f32], cube: usize| {
        let solid = (0..8).fold(0u8, |m, n| m | ((field[corner(cube, n)] < 0.0) as u8) << n);
        choices[solid as usize]
    };
    let is_cube = |i: usize| {
        i % row + 1 < size[0] && i / row % size[1] + 1 < size[1] && i / layer + 1 < size[2]
    };

    let view: &[f32] = field;
    let mut pending: Vec<usize> =
        (0..view.len()).into_par_iter().filter(|&i| is_cube(i) && choice(view, i) != 0).collect();
    // Filling only ever adds solid nodes, so this ends.
    while let Some(cube) = pending.pop() {
        let options = choice(field, cube);
        // The node closest to the wall changes the shape least.
        let Some(node) = (0..8)
            .filter(|n| options >> n & 1 == 1)
            .map(|n| corner(cube, n))
            .min_by(|&a, &b| field[a].total_cmp(&field[b]))
        else {
            continue;
        };
        field[node] = filled;
        // Every cube around the changed node may be pinched now.
        for n in 0..8 {
            let offset = corner(0, n);
            if node >= offset && is_cube(node - offset) {
                pending.push(node - offset);
            }
        }
    }
}
