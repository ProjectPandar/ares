use std::collections::{HashMap, hash_map::Entry};

use super::{Facet, Neighbors, OPEN_EDGE, nearby, repeated_corner};
use crate::{Point3, Triangle};

#[derive(Clone, Copy)]
pub(super) struct Edge {
    pub(super) facet: usize,
    pub(super) slot: usize,
    pub(super) backwards: bool,
}

const ISOLATED: [usize; 3] = [OPEN_EDGE; 3];

pub(super) fn exact_neighbors(facets: &[Facet]) -> Option<Vec<Neighbors>> {
    let neighbors = classify_exact(facets)?;
    neighbors.iter().all(is_closed).then_some(neighbors)
}

pub(super) fn closed_neighbors(facets: &mut Vec<Facet>) -> Option<Vec<Neighbors>> {
    match repaired_links(facets, RepairMode::ClosedExport)? {
        ImportTopology::Closed(links) => Some(links),
        ImportTopology::Open { .. } => None,
    }
}

pub(super) fn repair_neighbors(facets: &mut Vec<Facet>) -> Option<ImportTopology> {
    repaired_links(facets, RepairMode::Import)
}

pub(super) enum ImportTopology {
    Closed(Vec<Neighbors>),
    Open {
        candidate: Vec<Facet>,
        links: Vec<Neighbors>,
    },
}

enum RepairMode {
    ClosedExport,
    Import,
}

fn repaired_links(facets: &mut Vec<Facet>, mode: RepairMode) -> Option<ImportTopology> {
    let mut links = classify_exact(facets)?;
    if links.iter().all(is_closed) {
        return Some(ImportTopology::Closed(links));
    }
    let mut candidate = facets.clone();
    if !nearby::connect(&mut candidate, &mut links)? {
        return match mode {
            // connect.cpp:508,641-650: after the exact and nearby passes,
            // facets with no neighbors are removed; a closed remainder exports.
            RepairMode::ClosedExport => {
                remove_isolated(facets, &mut links)?;
                links
                    .iter()
                    .all(is_closed)
                    .then_some(ImportTopology::Closed(links))
            }
            RepairMode::Import if links.iter().all(|n| n.facet != ISOLATED) => {
                Some(ImportTopology::Open { candidate, links })
            }
            RepairMode::Import => {
                remove_isolated(facets, &mut links)?;
                Some(ImportTopology::Closed(links))
            }
        };
    }
    // connect.cpp:508,641-650: unconnected facets are removed after the weld passes.
    remove_isolated(&mut candidate, &mut links)?;
    // Keep the authored mesh unless the surviving weld links form a closed two-use mesh.
    if !links.iter().all(is_closed) || classify_exact(&candidate)? != links {
        return None;
    }
    *facets = candidate;
    Some(ImportTopology::Closed(links))
}

fn remove_isolated(facets: &mut Vec<Facet>, neighbors: &mut Vec<Neighbors>) -> Option<()> {
    let Some(mut index) = neighbors.iter().position(|n| !is_closed(n)) else {
        return Some(());
    };
    if neighbors[index..]
        .iter()
        .any(|n| !is_closed(n) && n.facet != ISOLATED)
        || neighbors.iter().all(|n| n.facet == ISOLATED)
    {
        return None;
    }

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
    Some(())
}

pub(super) fn is_closed(neighbors: &Neighbors) -> bool {
    !neighbors.facet.contains(&OPEN_EDGE)
}

// admesh/connect.cpp:54-86,177-246: every facet enters the exact hash
// table (no zero-area exclusion); an edge pairs only with a waiting edge
// of a different facet, the matched edge leaves the table, and later uses
// of the same edge insert fresh and pair separately.
fn classify_exact(facets: &[Facet]) -> Option<Vec<Neighbors>> {
    let mut edges: HashMap<_, Vec<Edge>> = HashMap::with_capacity(facets.len() * 3);
    let mut neighbors = vec![
        Neighbors {
            facet: ISOLATED,
            vnot: [0; 3],
        };
        facets.len()
    ];
    for (index, facet) in facets.iter().enumerate() {
        for slot in 0..3 {
            let (key, edge) = exact_edge(&facet.vertices, index, slot);
            let waiting = edges.entry(key).or_default();
            if let Some(position) = waiting.iter().position(|e| e.facet != index) {
                let previous = waiting.remove(position);
                record_neighbors(previous, edge, &mut neighbors);
            } else {
                waiting.push(edge);
            }
        }
    }
    Some(neighbors)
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
        // Repeated corners outside closed repair do not participate in fan links.
        if repeated_corner(points) {
            continue;
        }
        for slot in 0..3 {
            let (key, edge) = exact_edge(points, index, slot);
            match edges.entry(key) {
                Entry::Vacant(entry) => {
                    entry.insert(edge);
                }
                Entry::Occupied(entry) => {
                    record_neighbors(entry.remove(), edge, &mut neighbors);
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
        },
    )
}

pub(super) fn record_neighbors(previous: Edge, edge: Edge, neighbors: &mut [Neighbors]) {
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

pub(super) fn coordinates(point: Point3) -> [f32; 3] {
    [point.x, point.y, point.z]
}
