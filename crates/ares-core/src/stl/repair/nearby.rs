use std::collections::{HashMap, hash_map::Entry};

use super::connectivity::Edge;
use super::{OPEN_EDGE, State, coordinates};
use crate::Point3;

type Cell = [i32; 3];
type Key = [Cell; 2];

struct Grid {
    min: [f32; 3],
    tolerance: f32,
}

impl Grid {
    // admesh/connect.cpp:91-97: float-to-int32 cell index.
    fn cell(&self, point: Point3) -> Cell {
        let point = coordinates(point);
        std::array::from_fn(|axis| cell_component((point[axis] - self.min[axis]) / self.tolerance))
    }
}

// Native's cast outside the int32 range is undefined; all such quotients and
// NaN map to i32::MIN. With tolerance zero every quotient is infinite or NaN,
// so both endpoints share one cell and the pass skips every edge.
fn cell_component(value: f32) -> i32 {
    if value.is_nan() || !(-2_147_483_648.0..2_147_483_648.0).contains(&value) {
        i32::MIN
    } else {
        value as i32
    }
}

// Two edges of one triangle can share a key when two corners are in one cell.
struct Waiting {
    first: Edge,
    second: Option<Edge>,
}

// connect.cpp:87-113,177-239,481-506. Rebuild the table for each pass.
pub(super) fn connect(state: &mut State, tolerance: f32) -> Result<bool, crate::SliceError> {
    let grid = Grid {
        min: state.min,
        tolerance,
    };
    scan_grid(state, &grid)
}

fn scan_grid(state: &mut State, grid: &Grid) -> Result<bool, crate::SliceError> {
    let mut matched = false;
    let mut waiting = HashMap::new();
    for index in 0..state.facets.len() {
        let vertices = state.facets[index].vertices;
        for slot in 0..3 {
            if state.neighbors[index].facet[slot] != OPEN_EDGE {
                continue;
            }
            let a = grid.cell(vertices[slot]);
            let b = grid.cell(vertices[(slot + 1) % 3]);
            if a == b {
                continue;
            }
            let edge = Edge {
                facet: index,
                slot,
                backwards: a > b,
            };
            if let Some(previous) = pair(&mut waiting, [a.min(b), a.max(b)], edge) {
                weld(state, edge, previous)?;
                matched = true;
            }
        }
    }
    Ok(matched)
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

// connect.cpp:227-331,340-425. Select both endpoint writes before changing coordinates.
fn weld(state: &mut State, current: Edge, previous: Edge) -> Result<(), crate::SliceError> {
    state.record_neighbors(previous, current);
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
        let from = state.facets[current.facet].vertices[a];
        let to = state.facets[previous.facet].vertices[b];
        if from == to {
            None
        } else if state.neighbors[current.facet].facet[a] == OPEN_EDGE
            && state.neighbors[current.facet].facet[(a + 2) % 3] == OPEN_EDGE
        {
            Some((current, a, to))
        } else {
            Some((previous, b, from))
        }
    });
    for (edge, corner, point) in changes.into_iter().flatten() {
        let opposite = (edge.slot + 2) % 3;
        let vnot = opposite + 3 * usize::from((opposite + 2) % 3 == corner);
        propagate(state, edge.facet, vnot, point)?;
    }
    Ok(())
}

// connect.cpp:340-407 follows one side of the fan using its existing links.
fn propagate(
    state: &mut State,
    seed: usize,
    mut vnot: usize,
    point: Point3,
) -> Result<(), crate::SliceError> {
    let mut index = seed;
    let mut backwards = false;
    // There are six encoded corner states in each of two directions per facet.
    let bound = state.facets.len().saturating_mul(12);
    for _ in 0..bound {
        let flipped = vnot >= 3;
        let pivot = (vnot + if flipped == backwards { 1 } else { 2 }) % 3;
        backwards ^= flipped;
        let slot = if backwards { pivot } else { vnot % 3 };
        state.facets[index].vertices[pivot] = point;
        vnot = state.neighbors[index].vnot[slot];
        index = state.neighbors[index].facet[slot];
        if index == OPEN_EDGE || index == seed {
            return Ok(());
        }
    }
    Err(crate::SliceError::StlRepairCycle)
}
