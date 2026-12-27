//! Closes torn holes that lead into the hollow inside of a model.
//!
//! The 3D engine sometimes tears thin walls open. Through such a hole the outside leaks into
//! the hollow body, and one sees black spots. A hollow that connects to the open air only
//! through narrow gaps counts as a room, and its gaps are closed halfway through the wall.
//!
//! Openings that belong there stay: holes with open air on both sides have no room behind
//! them, and vents or the gaps between keys are large for the room they lead into.

/// Air at least this far from every wall, in cells, can be part of a room. So gaps up to
/// about twice this wide are closed; on the sample teapot the tears are up to 7 cells wide.
const ROOM_DEPTH: u32 = 4;
/// Gaps count as torn up to this share of the room's walls. Measured on six models: at most
/// 0.7% for tears, at least 2.9% for real openings.
const TORN_SHARE: f32 = 0.015;
/// Lengths of a step along one, two and three axes, in thirds of a cell.
const STEP: [u32; 4] = [0, 3, 4, 5];

#[derive(Clone, Copy, PartialEq)]
enum Air {
    Unknown,
    Open,
    Room,
}

/// Takes the rooms out of `outside`, a grid of nodes with x running fastest.
pub fn close_rooms(outside: &mut [bool], size: [usize; 3]) {
    let deep: Vec<bool> = wall_distances(outside, size).iter().map(|&d| d >= ROOM_DEPTH * STEP[1]).collect();
    let mut air = vec![Air::Unknown; outside.len()];

    // Everything at the rim of the grid is open air, and so is all deep air joined to it.
    let mut open: Vec<usize> = (0..outside.len()).filter(|&i| outside[i] && on_rim(i, size)).collect();
    open.iter().for_each(|&i| air[i] = Air::Open);
    let mut next = 0;
    while next < open.len() {
        for n in neighbours(open[next], size) {
            if deep[n] && air[n] == Air::Unknown {
                air[n] = Air::Open;
                open.push(n);
            }
        }
        next += 1;
    }
    let rooms: Vec<usize> = (0..outside.len()).filter(|&i| deep[i] && air[i] == Air::Unknown).collect();
    if rooms.is_empty() {
        return;
    }
    rooms.iter().for_each(|&i| air[i] = Air::Room);

    // Both kinds grow at the same speed through the remaining air, so they meet in the gaps.
    let mut front = [open, rooms].concat();
    while !front.is_empty() {
        let mut reached = vec![];
        for i in front {
            for n in neighbours(i, size) {
                if outside[n] && air[n] == Air::Unknown {
                    air[n] = air[i];
                    reached.push(n);
                }
            }
        }
        front = reached;
    }
    for room in connected(&air, size) {
        let beside = |kind: fn(bool, Air) -> bool| {
            room.iter().filter(|&&i| neighbours(i, size).any(|n| kind(outside[n], air[n]))).count()
        };
        let gaps = beside(|_, air| air == Air::Open);
        let walls = beside(|outside, _| !outside);
        if gaps as f32 <= TORN_SHARE * walls as f32 {
            room.iter().for_each(|&i| outside[i] = false);
        }
    }
}

/// The nodes of each room.
fn connected(air: &[Air], size: [usize; 3]) -> Vec<Vec<usize>> {
    let mut seen = vec![false; air.len()];
    let mut rooms = vec![];
    for first in 0..air.len() {
        if air[first] != Air::Room || seen[first] {
            continue;
        }
        seen[first] = true;
        let mut room = vec![first];
        let mut next = 0;
        while next < room.len() {
            for n in neighbours(room[next], size) {
                if air[n] == Air::Room && !seen[n] {
                    seen[n] = true;
                    room.push(n);
                }
            }
            next += 1;
        }
        rooms.push(room);
    }
    rooms
}

fn node(i: usize, size: [usize; 3]) -> [usize; 3] {
    [i % size[0], i / size[0] % size[1], i / size[0] / size[1]]
}

fn on_rim(i: usize, size: [usize; 3]) -> bool {
    let n = node(i, size);
    (0..3).any(|k| n[k] == 0 || n[k] + 1 == size[k])
}

fn neighbours(i: usize, size: [usize; 3]) -> impl Iterator<Item = usize> {
    let n = node(i, size);
    let strides = [1, size[0], size[0] * size[1]];
    (0..3).flat_map(move |k| {
        let before = (n[k] > 0).then(|| i - strides[k]);
        let after = (n[k] + 1 < size[k]).then(|| i + strides[k]);
        before.into_iter().chain(after)
    })
}

/// Distance from every node to the nearest one that is not outside, in thirds of a cell.
/// One sweep forwards and one backwards, each looking at the nodes already passed.
fn wall_distances(outside: &[bool], size: [usize; 3]) -> Vec<u32> {
    let far = u32::MAX / 2;
    let mut distances: Vec<u32> = outside.iter().map(|&out| if out { far } else { 0 }).collect();
    let passed: Vec<([i64; 3], u32)> = (0..13)
        .map(|i| {
            let step = [i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1];
            (step, STEP[step.iter().filter(|&&s| s != 0).count()])
        })
        .collect();
    let mut visit = |i: usize, direction: i64| {
        let n = node(i, size);
        for (step, length) in &passed {
            let to: [i64; 3] = std::array::from_fn(|k| n[k] as i64 + direction * step[k]);
            if (0..3).all(|k| to[k] >= 0 && to[k] < size[k] as i64) {
                let j = to[0] as usize + size[0] * (to[1] as usize + size[1] * to[2] as usize);
                distances[i] = distances[i].min(distances[j] + length);
            }
        }
    };
    (0..outside.len()).for_each(|i| visit(i, 1));
    (0..outside.len()).rev().for_each(|i| visit(i, -1));
    distances
}
