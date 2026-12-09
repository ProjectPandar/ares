use std::collections::{HashMap, hash_map::Entry};

use super::connectivity::{Edge, coordinates, is_closed, record_neighbors};
use super::{Facet, Neighbors, OPEN_EDGE};
use crate::Point3;

type Cell = [i32; 3];
type Key = [Cell; 2];

struct Grid {
    min: [f32; 3],
    tolerance: f32,
}

impl Grid {
    // stlinit.cpp:310–313 and connect.cpp:54–59, then TriangleMesh.cpp:114–137.
    fn passes(facets: &[Facet]) -> [Self; 2] {
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        let mut shortest = f32::INFINITY;
        let edges = facets.iter().flat_map(|facet| {
            let [a, b, c] = facet.vertices.map(coordinates);
            [(a, b), (b, c), (c, a)]
        });
        for (point, next) in edges {
            let mut span = 0.0_f32;
            for axis in 0..3 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
                span = span.max((point[axis] - next[axis]).abs());
            }
            shortest = shortest.min(span);
        }
        let [x, y, z] = std::array::from_fn(|axis| max[axis] - min[axis]);
        let increment = (x * x + (y * y + z * z)).sqrt() / 10_000.0;
        [shortest, shortest + increment].map(|tolerance| Self { min, tolerance })
    }

    fn cell(&self, point: Point3) -> Option<Cell> {
        let mut key = [0; 3];
        for (axis, coordinate) in coordinates(point).into_iter().enumerate() {
            let grid = (coordinate - self.min[axis]) / self.tolerance;
            // ADMesh's float-to-i32 conversion is undefined outside this domain.
            if !(0.0..2_147_483_648.0).contains(&grid) {
                return None;
            }
            key[axis] = grid as i32;
        }
        Some(key)
    }
}

// Two edges of one triangle can share a key when two corners are in one cell.
struct Waiting {
    first: Edge,
    second: Option<Edge>,
}

// connect.cpp:87–113,177–239,481–506. Rebuild the table for each pass.
pub(super) fn connect(facets: &mut [Facet], neighbors: &mut [Neighbors]) -> Option<bool> {
    let mut matched = false;
    for grid in Grid::passes(facets) {
        matched |= scan_grid(facets, neighbors, &grid)?;
        if neighbors.iter().all(is_closed) {
            break;
        }
    }
    Some(matched)
}

fn scan_grid(facets: &mut [Facet], neighbors: &mut [Neighbors], grid: &Grid) -> Option<bool> {
    let mut matched = false;
    let mut waiting = HashMap::new();
    for index in 0..facets.len() {
        let vertices = facets[index].vertices;
        for slot in 0..3 {
            if neighbors[index].facet[slot] != OPEN_EDGE {
                continue;
            }
            let a = grid.cell(vertices[slot])?;
            let b = grid.cell(vertices[(slot + 1) % 3])?;
            if a == b {
                continue;
            }
            let edge = Edge {
                facet: index,
                slot,
                backwards: a > b,
            };
            if let Some(previous) = pair(&mut waiting, [a.min(b), a.max(b)], edge) {
                weld(edge, previous, facets, neighbors)?;
                matched = true;
            }
        }
    }
    Some(matched)
}

fn pair(waiting: &mut HashMap<Key, Waiting>, key: Key, edge: Edge) -> Option<Edge> {
    match waiting.entry(key) {
        Entry::Vacant(entry) => {
            entry.insert(Waiting {
                first: edge,
                second: None,
            });
            None
        }
        Entry::Occupied(mut entry) if entry.get().first.facet == edge.facet => {
            entry.get_mut().second = Some(edge);
            None
        }
        Entry::Occupied(mut entry) => {
            let previous = entry.get().first;
            if let Some(second) = entry.get_mut().second.take() {
                entry.get_mut().first = second;
            } else {
                entry.remove();
            }
            Some(previous)
        }
    }
}

// connect.cpp:277–337,409–425. Select both endpoint writes before changing coordinates.
fn weld(
    current: Edge,
    previous: Edge,
    facets: &mut [Facet],
    neighbors: &mut [Neighbors],
) -> Option<()> {
    record_neighbors(previous, current, neighbors);
    let endpoints = |edge: Edge| {
        let first = edge.slot;
        let second = (first + 1) % 3;
        if edge.backwards {
            [second, first]
        } else {
            [first, second]
        }
    };
    let changes = std::array::from_fn::<_, 2, _>(|end| {
        let a = endpoints(current)[end];
        let b = endpoints(previous)[end];
        let from = facets[current.facet].vertices[a];
        let to = facets[previous.facet].vertices[b];
        if from == to {
            None
        } else if neighbors[current.facet].facet[a] == OPEN_EDGE
            && neighbors[current.facet].facet[(a + 2) % 3] == OPEN_EDGE
        {
            Some((current, a, to))
        } else {
            Some((previous, b, from))
        }
    });
    for (edge, corner, point) in changes.into_iter().flatten() {
        let opposite = (edge.slot + 2) % 3;
        let vnot = opposite + 3 * usize::from((opposite + 2) % 3 == corner);
        propagate(facets, neighbors, edge.facet, vnot, point)?;
    }
    Some(())
}

// connect.cpp:340–407 follows one side of the fan using its existing links.
fn propagate(
    facets: &mut [Facet],
    neighbors: &[Neighbors],
    seed: usize,
    mut vnot: usize,
    point: Point3,
) -> Option<()> {
    let mut index = seed;
    let mut backwards = false;
    // There are six encoded corner states in each of two directions per facet.
    for _ in 0..facets.len().saturating_mul(12) {
        let flipped = vnot >= 3;
        let pivot = (vnot + if flipped == backwards { 1 } else { 2 }) % 3;
        backwards ^= flipped;
        let slot = if backwards { pivot } else { vnot % 3 };
        facets[index].vertices[pivot] = point;
        vnot = neighbors[index].vnot[slot];
        index = neighbors[index].facet[slot];
        if index == OPEN_EDGE || index == seed {
            return Some(());
        }
    }
    None
}
