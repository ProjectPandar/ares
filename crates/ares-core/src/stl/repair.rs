mod connectivity;
mod nearby;
mod normals;
mod remove;
mod shared_vertices;
mod volume;

use crate::{Point3, SliceError};
pub(crate) use shared_vertices::index_vertices;

const OPEN_EDGE: usize = usize::MAX;

#[derive(Clone, Copy)]
pub(super) struct Facet {
    pub(super) normal: [f32; 3],
    pub(super) vertices: [Point3; 3],
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Neighbors {
    pub(super) facet: [usize; 3],
    pub(super) vnot: [usize; 3],
}

pub(super) struct ReadStats {
    pub(super) min: [f32; 3],
    pub(super) shortest_edge: f32,
    pub(super) bounding_diameter: f32,
}

impl ReadStats {
    // admesh/stlinit.cpp:349-367,397-398 during stl_read.
    pub(super) fn from_facets(facets: &[Facet]) -> Self {
        let Some(first) = facets.first() else {
            return Self {
                min: [0.0; 3],
                shortest_edge: 0.0,
                bounding_diameter: 0.0,
            };
        };
        let mut min = coordinates(first.vertices[0]);
        let mut max = min;
        let shortest_edge = span(first.vertices[0], first.vertices[1]);
        for point in facets.iter().flat_map(|facet| facet.vertices) {
            let point = coordinates(point);
            for axis in 0..3 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        }
        let [x, y, z] = std::array::from_fn(|axis| max[axis] - min[axis]);
        let bounding_diameter = (x * x + (y * y + z * z)).sqrt();
        Self {
            min,
            shortest_edge,
            bounding_diameter,
        }
    }
}

pub(super) struct State {
    pub(super) facets: Vec<Facet>,
    pub(super) neighbors: Vec<Neighbors>,
    pub(super) connected: [isize; 3],
    pub(super) degenerate_facets: usize,
    pub(super) shortest_edge: f32,
    pub(super) min: [f32; 3],
    pub(super) bounding_diameter: f32,
}

pub(super) struct Repaired {
    pub(super) vertices: Vec<[f32; 3]>,
    pub(super) triangles: Vec<[u32; 3]>,
    pub(super) volume: f32,
}

pub(super) fn into_mesh(facets: Vec<Facet>, stats: ReadStats) -> Result<Repaired, SliceError> {
    if facets.is_empty() {
        return Ok(Repaired {
            vertices: Vec::new(),
            triangles: Vec::new(),
            volume: 0.0,
        });
    }
    let mut state = State {
        facets,
        neighbors: Vec::new(),
        connected: [0; 3],
        degenerate_facets: 0,
        shortest_edge: stats.shortest_edge,
        min: stats.min,
        bounding_diameter: stats.bounding_diameter,
    };
    // TriangleMesh.cpp:95-195, admesh/connect.cpp:508-650.
    connectivity::exact(&mut state);
    if state.facets.is_empty() {
        return Err(degenerate_remainder_error());
    }
    let mut tolerance = state.shortest_edge;
    let increment = state.bounding_diameter / 10000.0;
    if state.connected[2] < state.facets.len() as isize {
        for _ in 0..2 {
            if state.connected[2] < state.facets.len() as isize {
                nearby::connect(&mut state, tolerance)?;
                tolerance += increment;
            } else {
                break;
            }
        }
    }
    if state.connected[2] < state.facets.len() as isize {
        remove::unconnected(&mut state);
    }
    if state.facets.is_empty() {
        if state.degenerate_facets > 0 {
            return Err(degenerate_remainder_error());
        }
        return Err(SliceError::InvalidInput(
            "Loading of a model file failed.".to_owned(),
        ));
    }
    finish_normals(&mut state);
    if state.degenerate_facets > 0 && !state.facets.is_empty() {
        connectivity::exact(&mut state);
    }
    let (vertices, triangles) = shared_vertices::index_linked(&state.facets, &state.neighbors);
    let volume = volume::its_volume(&vertices, &triangles);
    Ok(Repaired {
        vertices,
        triangles,
        volume,
    })
}

impl State {
    pub(super) fn record_neighbors(
        &mut self,
        previous: connectivity::Edge,
        edge: connectivity::Edge,
    ) {
        connectivity::link(&mut self.neighbors, previous, edge);
        for facet in [edge.facet, previous.facet] {
            let count = self.neighbors[facet]
                .facet
                .iter()
                .filter(|&&neighbor| neighbor != OPEN_EDGE)
                .count();
            match count {
                1 => self.connected[0] += 1,
                2 => self.connected[1] += 1,
                3 => self.connected[2] += 1,
                _ => {}
            }
        }
    }

    pub(super) fn update_shortest(&mut self, a: Point3, b: Point3) {
        self.shortest_edge = self.shortest_edge.min(span(a, b));
    }
}

fn finish_normals(state: &mut State) {
    normals::fix_directions(&mut state.facets, &mut state.neighbors);
    for facet in &mut state.facets {
        normals::check_normal(facet, true);
    }
    if volume::calculate(&state.facets) < 0.0 {
        for index in 0..state.facets.len() {
            normals::reverse_facet(&mut state.facets, &mut state.neighbors, index);
            state.facets[index].normal = normals::calculate(&state.facets[index]);
        }
    }
}

fn degenerate_remainder_error() -> SliceError {
    SliceError::InvalidInput(
        "degenerate facet: repeated-corner facet removed on import but no facet remains".to_owned(),
    )
}

pub(super) fn span(a: Point3, b: Point3) -> f32 {
    let a = coordinates(a);
    let b = coordinates(b);
    (0..3)
        .map(|axis| (a[axis] - b[axis]).abs())
        .fold(0.0_f32, f32::max)
}

pub(super) fn repeated_corner(&[a, b, c]: &[Point3; 3]) -> bool {
    a == b || b == c || c == a
}

pub(super) fn coordinates(point: Point3) -> [f32; 3] {
    [point.x, point.y, point.z]
}
