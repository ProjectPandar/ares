use std::collections::{HashMap, hash_map::Entry};

use super::{Facet, Neighbors, OPEN_EDGE};
use crate::{Point3, Triangle};

struct Edge {
    facet: usize,
    slot: usize,
    backwards: bool,
    paired: bool,
}

const OPEN: usize = usize::MAX;
const ISOLATED: [usize; 3] = [OPEN; 3];

pub(super) fn exact_neighbors(facets: &[Facet]) -> Option<Vec<Neighbors>> {
    let neighbors = classify_exact(facets)?;
    neighbors.iter().all(is_closed).then_some(neighbors)
}

pub(super) fn repair_neighbors(facets: &mut Vec<Facet>) -> Option<Vec<Neighbors>> {
    let mut neighbors = classify_exact(facets)?;
    let Some(mut index) = neighbors.iter().position(|n| !is_closed(n)) else {
        return Some(neighbors);
    };
    if neighbors[index..]
        .iter()
        .any(|n| !is_closed(n) && n.facet != ISOLATED)
        || neighbors.iter().all(|n| n.facet == ISOLATED)
    {
        return None;
    }
    require_no_nearby_match(facets, &neighbors)?;

    // admesh/connect.cpp:513–543,640–650: replace with the last facet and recheck the slot.
    while index < neighbors.len() {
        if neighbors[index].facet != ISOLATED {
            index += 1;
            continue;
        }
        facets.swap_remove(index);
        neighbors.swap_remove(index);
        if index < neighbors.len() && neighbors[index].facet != ISOLATED {
            let Neighbors { facet, vnot } = neighbors[index];
            for (other, opposite) in facet.into_iter().zip(vnot) {
                neighbors[other].facet[(opposite + 1) % 3] = index;
            }
        }
    }
    Some(neighbors)
}

fn is_closed(neighbors: &Neighbors) -> bool {
    !neighbors.facet.contains(&OPEN)
}

// admesh/connect.cpp: HashEdge::load_exact and record_neighbors, two-use domain.
fn classify_exact(facets: &[Facet]) -> Option<Vec<Neighbors>> {
    let mut edges = HashMap::with_capacity(facets.len() * 3);
    let mut neighbors = vec![
        Neighbors {
            facet: ISOLATED,
            vnot: [0; 3],
        };
        facets.len()
    ];
    for (index, facet) in facets.iter().enumerate() {
        if degenerate(facet) {
            return None;
        }
        for slot in 0..3 {
            let (key, edge) = exact_edge(&facet.vertices, index, slot);
            match edges.entry(key) {
                Entry::Vacant(entry) => {
                    entry.insert(edge);
                }
                Entry::Occupied(entry) if entry.get().paired || entry.get().facet == index => {
                    return None;
                }
                Entry::Occupied(mut entry) => {
                    let previous = entry.get_mut();
                    record_neighbors(previous, &edge, &mut neighbors);
                    previous.paired = true;
                }
            }
        }
    }
    Some(neighbors)
}

// TriangleMesh.cpp:114–137, admesh/connect.cpp:87–113,481–506. This only
// detects matches between the still-open edges; it does not weld them.
fn require_no_nearby_match(facets: &[Facet], neighbors: &[Neighbors]) -> Option<()> {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    let mut shortest = f32::INFINITY;
    for f in facets {
        let vertices = f.vertices.map(coordinates);
        for slot in 0..3 {
            let point = vertices[slot];
            let next = vertices[(slot + 1) % 3];
            let mut length = 0.0_f32;
            for axis in 0..3 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
                length = length.max((point[axis] - next[axis]).abs());
            }
            shortest = shortest.min(length);
        }
    }
    let [x, y, z] = std::array::from_fn(|axis| max[axis] - min[axis]);
    let increment = (x * x + (y * y + z * z)).sqrt() / 10_000.0;
    let mut keys = HashMap::new();
    for tolerance in [shortest, shortest + increment] {
        keys.clear();
        for (index, (facet, neighbors)) in facets.iter().zip(neighbors).enumerate() {
            if neighbors.facet != ISOLATED {
                continue;
            }
            let [a, b, c] = nearby_cells(facet, min, tolerance)?;
            if [(a, b), (b, c), (c, a)].into_iter().any(|(a, b)| {
                a != b
                    && keys
                        .insert([a.min(b), a.max(b)], index)
                        .is_some_and(|previous| previous != index)
            }) {
                return None;
            }
        }
    }
    Some(())
}

fn nearby_cells(facet: &Facet, min: [f32; 3], tolerance: f32) -> Option<[[i32; 3]; 3]> {
    let mut cells = [[0; 3]; 3];
    for (cell, point) in cells.iter_mut().zip(facet.vertices.map(coordinates)) {
        for axis in 0..3 {
            let grid = (point[axis] - min[axis]) / tolerance;
            // A nonrepresentable float-to-i32 conversion is outside admesh's defined domain.
            if !(0.0..2_147_483_648.0).contains(&grid) {
                return None;
            }
            cell[axis] = grid as i32;
        }
    }
    Some(cells)
}

// ADMesh removes each matched edge from the table, leaving later uses to pair separately.
pub(super) fn fan_neighbors(facets: &[Triangle]) -> Vec<Neighbors> {
    let mut edges = HashMap::with_capacity(facets.len() * 3 / 2);
    let mut neighbors = vec![
        Neighbors {
            facet: [OPEN_EDGE; 3],
            vnot: [0; 3]
        };
        facets.len()
    ];
    for (index, facet) in facets.iter().enumerate() {
        let points = facet.vertices();
        let [a, b, c] = points.map(coordinates);
        // Native exact matching excludes these facets. Ares keeps the facets themselves.
        if a == b || b == c || c == a {
            continue;
        }
        for slot in 0..3 {
            let (key, edge) = exact_edge(points, index, slot);
            match edges.entry(key) {
                Entry::Vacant(entry) => {
                    entry.insert(edge);
                }
                Entry::Occupied(entry) => {
                    record_neighbors(&entry.remove(), &edge, &mut neighbors);
                }
            }
        }
    }
    neighbors
}

fn exact_edge(points: &[Point3; 3], facet: usize, slot: usize) -> ([[u32; 3]; 2], Edge) {
    let a = coordinates(points[slot]);
    let b = coordinates(points[(slot + 1) % 3]);
    let lower = if a[0] != b[0] {
        a[0] < b[0]
    } else if a[1] != b[1] {
        a[1] < b[1]
    } else {
        a[2] < b[2]
    };
    let key = if lower { [a, b] } else { [b, a] }.map(coordinate_key);
    (
        key,
        Edge {
            facet,
            slot,
            backwards: !lower,
            paired: false,
        },
    )
}

fn record_neighbors(previous: &Edge, edge: &Edge, neighbors: &mut [Neighbors]) {
    let direction = if previous.backwards == edge.backwards {
        3
    } else {
        0
    };
    neighbors[edge.facet].facet[edge.slot] = previous.facet;
    neighbors[edge.facet].vnot[edge.slot] = (previous.slot + 2) % 3 + direction;
    neighbors[previous.facet].facet[previous.slot] = edge.facet;
    neighbors[previous.facet].vnot[previous.slot] = (edge.slot + 2) % 3 + direction;
}

fn coordinate_key(point: [f32; 3]) -> [u32; 3] {
    point.map(|coordinate| {
        if coordinate == 0.0 {
            0
        } else {
            coordinate.to_bits()
        }
    })
}

fn coordinates(point: Point3) -> [f32; 3] {
    [point.x, point.y, point.z]
}

fn degenerate(facet: &Facet) -> bool {
    let [a, b, c] = facet
        .vertices
        .map(|point| coordinates(point).map(f64::from));
    let u: [f64; 3] = std::array::from_fn(|axis| b[axis] - a[axis]);
    let v: [f64; 3] = std::array::from_fn(|axis| c[axis] - a[axis]);
    [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ] == [0.0; 3]
}
