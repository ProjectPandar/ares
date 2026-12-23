use super::{Neighbors, OPEN_EDGE, State};

pub(super) fn unconnected(state: &mut State) {
    // admesh/connect.cpp:508-650 stl_remove_unconnected_facets.
    let mut index = 0;
    while index < state.facets.len() {
        let [a, b, c] = state.facets[index].vertices;
        if a == b || a == c || b == c {
            remove_degenerate(state, index);
        } else {
            index += 1;
        }
    }
    if state.connected[0] < state.facets.len() as isize {
        let mut index = 0;
        while index < state.facets.len() {
            if num_neighbors(&state.neighbors[index]) == 0 {
                remove_facet(state, index);
            } else {
                index += 1;
            }
        }
    }
}

fn remove_facet(state: &mut State, facet: usize) {
    let count = num_neighbors(&state.neighbors[facet]);
    if count >= 1 {
        state.connected[0] -= 1;
    }
    if count >= 2 {
        state.connected[1] -= 1;
    }
    if count >= 3 {
        state.connected[2] -= 1;
    }
    let last = state.facets.len() - 1;
    if facet < last {
        state.facets[facet] = state.facets[last];
        state.neighbors[facet] = state.neighbors[last];
        let moved = state.neighbors[facet];
        for slot in 0..3 {
            let neighbor = moved.facet[slot];
            if neighbor == OPEN_EDGE {
                continue;
            }
            let opposite = (moved.vnot[slot] + 1) % 3;
            if state.neighbors[neighbor].facet[opposite] == last {
                state.neighbors[neighbor].facet[opposite] = facet;
            }
        }
    }
    state.facets.pop();
    state.neighbors.pop();
}

fn remove_degenerate(state: &mut State, facet: usize) {
    let vertices = state.facets[facet].vertices;
    let neighbors = state.neighbors[facet];
    let edge_to_collapse = if vertices[0] == vertices[1] {
        if vertices[1] == vertices[2] {
            if neighbors.facet[0] == OPEN_EDGE {
                0
            } else if neighbors.facet[1] == OPEN_EDGE {
                1
            } else {
                2
            }
        } else {
            0
        }
    } else if vertices[1] == vertices[2] {
        1
    } else if vertices[2] == vertices[0] {
        2
    } else {
        return;
    };
    let edge = [
        (edge_to_collapse + 1) % 3,
        (edge_to_collapse + 2) % 3,
        edge_to_collapse,
    ];
    let neighbor = edge.map(|slot| neighbors.facet[slot]);
    let mut vnot = edge.map(|slot| neighbors.vnot[slot]);
    if neighbor[0] == OPEN_EDGE && neighbor[1] != OPEN_EDGE {
        update_connects_remove_1(state, neighbor[1]);
    }
    if neighbor[1] == OPEN_EDGE && neighbor[0] != OPEN_EDGE {
        update_connects_remove_1(state, neighbor[0]);
    }
    if neighbor[0] != OPEN_EDGE {
        if neighbor[1] != OPEN_EDGE {
            adjust_bridge_vnot(&mut vnot);
        }
        state.neighbors[neighbor[0]].facet[(vnot[0] + 1) % 3] = if neighbor[0] == neighbor[1] {
            OPEN_EDGE
        } else {
            neighbor[1]
        };
        state.neighbors[neighbor[0]].vnot[(vnot[0] + 1) % 3] = vnot[1];
    }
    if neighbor[1] != OPEN_EDGE {
        state.neighbors[neighbor[1]].facet[(vnot[1] + 1) % 3] = if neighbor[0] == neighbor[1] {
            OPEN_EDGE
        } else {
            neighbor[0]
        };
        state.neighbors[neighbor[1]].vnot[(vnot[1] + 1) % 3] = vnot[0];
    }
    if neighbor[2] != OPEN_EDGE {
        update_connects_remove_1(state, neighbor[2]);
        state.neighbors[neighbor[2]].facet[(vnot[2] + 1) % 3] = OPEN_EDGE;
    }
    remove_facet(state, facet);
}

fn adjust_bridge_vnot(vnot: &mut [usize; 3]) {
    match (vnot[0] > 2, vnot[1] > 2) {
        (true, true) => {
            vnot[0] -= 3;
            vnot[1] -= 3;
        }
        (false, true) => vnot[0] += 3,
        (true, false) => vnot[1] += 3,
        (false, false) => {}
    }
}

fn update_connects_remove_1(state: &mut State, facet: usize) {
    match num_neighbors(&state.neighbors[facet]) {
        1 => state.connected[0] -= 1,
        2 => state.connected[1] -= 1,
        3 => state.connected[2] -= 1,
        _ => {}
    }
}

fn num_neighbors(neighbors: &Neighbors) -> usize {
    neighbors
        .facet
        .iter()
        .filter(|&&neighbor| neighbor != OPEN_EDGE)
        .count()
}
