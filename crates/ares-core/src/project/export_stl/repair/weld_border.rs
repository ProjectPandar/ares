//! Weld-border ladder (`MeshRepair.cpp:455-497`, loop `:1089-1100`):
//! border vertices within the smaller per-vertex radius (the rung
//! tolerance, capped by a quarter of the shortest incident edge)
//! are united to the smaller index; coordinates never move. The
//! ported clean re-runs after every welding rung and the loop
//! stops when the open fraction drops below one half.

use std::collections::{BTreeSet, HashMap};

use super::{Face, Vertex, cleaned_faces, find, merged_indices, union};

type Point = [f64; 3];

fn point(vertex: Vertex) -> Point {
    vertex.map(f64::from)
}

fn squared_distance(a: Point, b: Point) -> f64 {
    (0..3).map(|axis| (a[axis] - b[axis]).powi(2)).sum()
}

struct Topology {
    border: Vec<usize>,
    open_fraction: f64,
}

fn topology_of(faces: &[Face]) -> Topology {
    let mut edges: HashMap<(usize, usize), usize> = HashMap::new();
    for &[a, b, c] in faces {
        for (from, to) in [(a, b), (b, c), (c, a)] {
            *edges.entry((from.min(to), from.max(to))).or_default() += 1;
        }
    }
    let border: BTreeSet<usize> = edges
        .iter()
        .filter(|(_, count)| **count == 1)
        .flat_map(|(&(a, b), _)| [a, b])
        .collect();
    let open_fraction = if edges.is_empty() {
        0.0
    } else {
        (border.len() / 2) as f64 / edges.len() as f64
    };
    Topology {
        border: border.into_iter().collect(),
        open_fraction,
    }
}

/// Clean the soup exactly, then run the ladder. Returns the
/// laddered faces with provenance groups over the input faces.
pub(super) fn laddered_soup(
    vertices: &[Vertex],
    faces: &[Face],
) -> Option<(Vec<Face>, Vec<Vec<usize>>)> {
    let merged = merged_indices(vertices);
    let (cleaned, provenance) = cleaned_faces(faces, &merged).ok()?;
    weld_border_ladder(vertices, &cleaned, &provenance)
}

pub(super) fn weld_border_ladder(
    vertices: &[Vertex],
    faces: &[Face],
    provenance: &[Vec<usize>],
) -> Option<(Vec<Face>, Vec<Vec<usize>>)> {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for &vertex in vertices {
        for axis in 0..3 {
            let value = f64::from(vertex[axis]);
            lo[axis] = lo[axis].min(value);
            hi[axis] = hi[axis].max(value);
        }
    }
    let tolerance = 1e-4
        * (0..3)
            .map(|axis| (hi[axis] - lo[axis]).powi(2))
            .sum::<f64>()
            .sqrt();
    let mut faces = faces.to_vec();
    let mut provenance = provenance.to_vec();
    let mut topology = topology_of(&faces);
    let mut rung = tolerance;
    while rung > 0.0 && rung <= 100.0 * tolerance {
        if weld_once(vertices, &mut faces, &topology.border, rung) > 0 {
            let identity: Vec<usize> = (0..vertices.len()).collect();
            let (cleaned, groups) = cleaned_faces(&faces, &identity).ok()?;
            provenance = groups
                .iter()
                .map(|group| {
                    group
                        .iter()
                        .flat_map(|&index| provenance[index].iter().copied())
                        .collect()
                })
                .collect();
            faces = cleaned;
            topology = topology_of(&faces);
        }
        if topology.open_fraction < 0.5 {
            break;
        }
        rung *= 10.0;
    }
    Some((faces, provenance))
}

fn weld_once(vertices: &[Vertex], faces: &mut [Face], border: &[usize], rung: f64) -> usize {
    if border.is_empty() {
        return 0;
    }
    let mut radius = vec![rung; vertices.len()];
    for &[a, b, c] in faces.iter() {
        for (from, to) in [(a, b), (b, c), (c, a)] {
            let r = 0.25 * squared_distance(point(vertices[from]), point(vertices[to])).sqrt();
            radius[from] = radius[from].min(r);
            radius[to] = radius[to].min(r);
        }
    }
    let cell_of = |vertex: usize| {
        let p = point(vertices[vertex]);
        [0, 1, 2].map(|axis| (p[axis] / rung).floor() as i64)
    };
    let mut grid: HashMap<[i64; 3], Vec<usize>> = HashMap::new();
    for &vertex in border {
        grid.entry(cell_of(vertex)).or_default().push(vertex);
    }
    let mut parents: Vec<usize> = (0..vertices.len()).collect();
    for &vertex in border {
        for neighbor in neighbor_cells(cell_of(vertex)) {
            if let Some(candidates) = grid.get(&neighbor) {
                union_candidates(&mut parents, vertices, &radius, candidates, vertex);
            }
        }
    }
    let welded = border
        .iter()
        .filter(|&&vertex| find(&mut parents, vertex) != vertex)
        .count();
    if welded > 0 {
        for face in faces.iter_mut() {
            for index in face.iter_mut() {
                *index = find(&mut parents, *index);
            }
        }
    }
    welded
}

/// Map attempt provenance (over laddered faces) back to groups
/// over the original faces.
pub(super) fn remap_provenance(
    ladder_provenance: &[Vec<usize>],
    groups: Vec<Vec<usize>>,
) -> Vec<Vec<usize>> {
    groups
        .into_iter()
        .map(|group| {
            group
                .iter()
                .flat_map(|&index| ladder_provenance[index].iter().copied())
                .collect()
        })
        .collect()
}

fn neighbor_cells(cell: [i64; 3]) -> Vec<[i64; 3]> {
    let mut cells = Vec::with_capacity(27);
    for dx in -1..=1 {
        for dy in -1..=1 {
            for dz in -1..=1 {
                cells.push([cell[0] + dx, cell[1] + dy, cell[2] + dz]);
            }
        }
    }
    cells
}

fn union_candidates(
    parents: &mut [usize],
    vertices: &[Vertex],
    radius: &[f64],
    candidates: &[usize],
    vertex: usize,
) {
    for &other in candidates {
        if other < vertex
            && squared_distance(point(vertices[other]), point(vertices[vertex]))
                <= radius[other].min(radius[vertex]).powi(2)
        {
            union(parents, other, vertex);
        }
    }
}
