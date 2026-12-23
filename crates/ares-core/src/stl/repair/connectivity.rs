use std::collections::{HashMap, hash_map::Entry};

use super::{Neighbors, OPEN_EDGE, State, coordinates, repeated_corner, span};
use crate::{Point3, Triangle};

#[derive(Clone, Copy)]
pub(crate) struct Edge {
    pub(super) facet: usize,
    pub(super) slot: usize,
    pub(super) backwards: bool,
}

const ISOLATED: [usize; 3] = [OPEN_EDGE; 3];

// admesh/connect.cpp:432-476 stl_check_facets_exact, including the
// repeated-corner removal loop and the shortest-edge update in load_exact.
pub(super) fn exact(state: &mut State) {
    let mut slot = 0;
    while slot < state.facets.len() {
        if repeated_corner(&state.facets[slot].vertices) {
            state.facets.swap_remove(slot);
            state.degenerate_facets += 1;
        } else {
            slot += 1;
        }
    }
    state.neighbors = vec![
        Neighbors {
            facet: ISOLATED,
            vnot: [0; 3],
        };
        state.facets.len()
    ];
    state.connected = [0; 3];
    let State {
        facets,
        neighbors,
        connected,
        shortest_edge,
        ..
    } = state;
    connect_exact_edges(
        facets
            .iter()
            .enumerate()
            .map(|(index, facet)| (index, facet.vertices)),
        |a, b| *shortest_edge = shortest_edge.min(span(a, b)),
        |previous, edge| record_neighbors(neighbors, connected, previous, edge),
    );
}

pub(super) fn record_neighbors(
    neighbors: &mut [Neighbors],
    connected: &mut [isize; 3],
    previous: Edge,
    edge: Edge,
) {
    link(neighbors, previous, edge);
    for facet in [edge.facet, previous.facet] {
        bump_connected(neighbors, facet, connected);
    }
}

// connect.cpp:232-275 record_neighbors, without the statistics counters.
pub(super) fn link(neighbors: &mut [Neighbors], previous: Edge, edge: Edge) {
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

// Non-linked fallback used by plain mesh loaders that only hold a triangle soup.
pub(super) fn fan_neighbors(facets: &[Triangle]) -> Vec<Neighbors> {
    let mut neighbors = vec![
        Neighbors {
            facet: [OPEN_EDGE; 3],
            vnot: [0; 3],
        };
        facets.len()
    ];
    connect_exact_edges(
        facets.iter().enumerate().filter_map(|(index, facet)| {
            let points = *facet.vertices();
            (!repeated_corner(&points)).then_some((index, points))
        }),
        |_, _| {},
        |previous, edge| link(&mut neighbors, previous, edge),
    );
    neighbors
}

fn connect_exact_edges(
    facets: impl IntoIterator<Item = (usize, [Point3; 3])>,
    mut on_edge: impl FnMut(Point3, Point3),
    mut on_pair: impl FnMut(Edge, Edge),
) {
    let mut edges: HashMap<_, Edge> = HashMap::new();
    for (index, points) in facets {
        for slot in 0..3 {
            on_edge(points[slot], points[(slot + 1) % 3]);
            let (key, edge) = exact_edge(&points, index, slot);
            match edges.entry(key) {
                Entry::Vacant(entry) => {
                    entry.insert(edge);
                }
                Entry::Occupied(entry) => on_pair(entry.remove(), edge),
            }
        }
    }
}

fn bump_connected(neighbors: &[Neighbors], facet: usize, connected: &mut [isize; 3]) {
    let count = neighbors[facet]
        .facet
        .iter()
        .filter(|&&neighbor| neighbor != OPEN_EDGE)
        .count();
    match count {
        1 => connected[0] += 1,
        2 => connected[1] += 1,
        3 => connected[2] += 1,
        _ => {}
    }
}

pub(super) fn exact_edge(points: &[Point3; 3], facet: usize, slot: usize) -> ([[u32; 3]; 2], Edge) {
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

fn coordinate_key(point: [f32; 3]) -> [u32; 3] {
    point.map(|coordinate| {
        if coordinate == 0.0 {
            0
        } else {
            coordinate.to_bits()
        }
    })
}
