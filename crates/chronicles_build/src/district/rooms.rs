//! Locate rooms using walking distance through the floor. Straight-line
//! distance would treat the open space between two wings as a shortcut.
use super::*;
const N: usize = MAX_GRID as usize;
const SIDE: usize = N * N;
fn slot((i, j): Cell) -> usize {
    i as usize * N + j as usize
}
fn cell(k: usize) -> Cell {
    ((k / N) as i32, (k % N) as i32)
}

fn neighbours(k: usize) -> impl Iterator<Item = usize> {
    [
        k.wrapping_sub(N),
        k + N,
        if k % N == 0 { SIDE } else { k - 1 },
        if k % N == N - 1 { SIDE } else { k + 1 },
    ]
    .into_iter()
    .filter(|&p| p < SIDE)
}
fn distances(floor: &[bool; SIDE], start: usize) -> [u16; SIDE] {
    let mut dist = [u16::MAX; SIDE];
    let mut queue = [start; SIDE];
    let (mut head, mut tail) = (0, 1);
    dist[start] = 0;
    while head < tail {
        let k = queue[head];
        head += 1;
        for j in neighbours(k) {
            if floor[j] && dist[j] == u16::MAX {
                dist[j] = dist[k] + 1;
                queue[tail] = j;
                tail += 1;
            }
        }
    }
    dist
}
pub(super) fn furnish_plan(bp: &mut Blueprint, cells: &[Cell], front: Cell, store: bool) {
    let start = slot(front);
    let mut floor = [false; SIDE];
    let mut broad = [false; SIDE];
    for &p in cells {
        floor[slot(p)] = true;
    }
    for &p in cells {
        let i = slot(p);
        if i % N + 1 == N || i / N + 1 == N {
            continue;
        }
        let square = [i, i + 1, i + N, i + N + 1];
        if square.iter().all(|&j| floor[j]) {
            for j in square {
                broad[j] = true;
            }
        }
    }
    let mut rooms = [None; SIDE];
    let mut queue = [0usize; SIDE];
    let mut tail = 1;
    queue[0] = start;
    rooms[start] = Some(if store {
        RoomKind::Storage
    } else {
        RoomKind::Hall
    });
    if !store {
        let entry = distances(&floor, start);
        let back = (0..SIDE)
            .filter(|&k| broad[k])
            .max_by_key(|&k| entry[k])
            .unwrap_or(start);
        // The front hall and each new room need a usable square.
        if cells.len() >= 8 && back != start {
            rooms[back] = Some(RoomKind::Bedroom);
            queue[tail] = back;
            tail += 1;
            if cells.len() >= 12 {
                let bed = distances(&floor, back);
                let choice = (0..SIDE)
                    .filter(|&k| broad[k] && entry[k] >= 2 && bed[k] >= 2)
                    .max_by_key(|&k| (entry[k].min(bed[k]), bed[k], k));
                if let Some(k) = choice {
                    rooms[k] = Some(RoomKind::Kitchen);
                    queue[tail] = k;
                    tail += 1;
                }
            }
        }
    }
    // A single flood from all seeds makes each room connected by
    // construction. Ties favour the hall and its circulation space.
    let mut head = 0;
    while head < tail {
        let k = queue[head];
        head += 1;
        let (i, j) = cell(k);
        bp.cells.insert((i as i8, j as i8), rooms[k].unwrap());
        for q in neighbours(k) {
            if floor[q] && rooms[q].is_none() {
                rooms[q] = rooms[k];
                queue[tail] = q;
                tail += 1;
            }
        }
    }
    // Choose a different furnishing site when a wall backs onto a
    // threshold or narrow link. Do it before placing the chimney.
    crate::architect::adapt_plan(bp, Some(&|x, z| broad[slot((i32::from(x), i32::from(z)))]));
}
