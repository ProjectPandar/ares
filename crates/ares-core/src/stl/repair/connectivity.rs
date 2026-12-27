use std::collections::{HashMap, hash_map::Entry};
use std::hash::{BuildHasher, Hasher};

use super::{Neighbors, OPEN_EDGE, State, coordinates, repeated_corner, span};
use crate::{Point3, Triangle};

#[derive(Clone, Copy)]
pub(crate) struct Edge {
    pub(super) facet: usize,
    pub(super) slot: usize,
    pub(super) backwards: bool,
}

const ISOLATED: [usize; 3] = [OPEN_EDGE; 3];
const PACKED_FACET_LIMIT: usize = 1 << 29;

#[derive(Clone, Copy)]
struct PackedEdge(u32);

impl PackedEdge {
    #[inline]
    fn pack(edge: Edge) -> Self {
        Self((edge.facet as u32) << 3 | (edge.slot as u32) << 1 | u32::from(edge.backwards))
    }

    #[inline]
    fn unpack(self) -> Edge {
        Edge {
            facet: (self.0 >> 3) as usize,
            slot: ((self.0 >> 1) & 3) as usize,
            backwards: self.0 & 1 != 0,
        }
    }
}

#[derive(Clone, Default)]
struct EdgeBuildHasher;

struct EdgeHasher(u64);

impl BuildHasher for EdgeBuildHasher {
    type Hasher = EdgeHasher;

    #[inline]
    fn build_hasher(&self) -> EdgeHasher {
        EdgeHasher(0xcbf2_9ce4_8422_2325)
    }
}

impl Hasher for EdgeHasher {
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }

    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.write_u64(u64::from(byte));
        }
    }

    #[inline]
    fn write_u32(&mut self, value: u32) {
        self.write_u64(u64::from(value));
    }

    #[inline]
    fn write_u64(&mut self, value: u64) {
        self.0 = (self.0 ^ value).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        self.0 = self.0.rotate_left(31);
    }

    #[inline]
    fn write_usize(&mut self, value: usize) {
        self.write_u64(value as u64);
    }
}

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
    let facet_count = state.facets.len();
    state.neighbors = vec![
        Neighbors {
            facet: ISOLATED,
            vnot: [0; 3],
        };
        facet_count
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
        facet_count,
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
    let facet_count = facets.len();
    connect_exact_edges(
        facet_count,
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
    facet_count: usize,
    facets: impl IntoIterator<Item = (usize, [Point3; 3])>,
    mut on_edge: impl FnMut(Point3, Point3),
    mut on_pair: impl FnMut(Edge, Edge),
) {
    if facet_count < PACKED_FACET_LIMIT {
        connect_packed_edges(facet_count, facets, &mut on_edge, &mut on_pair);
    } else {
        connect_unpacked_edges(facets, &mut on_edge, &mut on_pair);
    }
}

fn connect_packed_edges(
    facet_count: usize,
    facets: impl IntoIterator<Item = (usize, [Point3; 3])>,
    mut on_edge: impl FnMut(Point3, Point3),
    mut on_pair: impl FnMut(Edge, Edge),
) {
    let mut edges: HashMap<_, PackedEdge, EdgeBuildHasher> =
        HashMap::with_capacity_and_hasher(facet_count.saturating_mul(3) / 2, EdgeBuildHasher);
    for (index, points) in facets {
        for slot in 0..3 {
            on_edge(points[slot], points[(slot + 1) % 3]);
            let (key, edge) = exact_edge(&points, index, slot);
            match edges.entry(key) {
                Entry::Vacant(entry) => {
                    entry.insert(PackedEdge::pack(edge));
                }
                Entry::Occupied(entry) => on_pair(entry.remove().unpack(), edge),
            }
        }
    }
}

fn connect_unpacked_edges(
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
