//! Border welding on the remainder before repair units are formed
//! (`MeshRepair.cpp:455-497,1080-1103`).

use std::collections::HashMap;

use super::{Face, Vertex, cleaned_faces, dot, find, merged_indices, minus, soup::Shell, union};

/// Clean and weld the faces in `rest`, then renumber their vertices by first
/// use as `clean_soup` does.
pub(super) fn clean(
    vertices: &[Vertex],
    faces: &[Face],
    rest: Vec<usize>,
    tolerance: f64,
) -> Shell {
    let open: Vec<Face> = rest.iter().map(|&f| faces[f]).collect();
    let mut sources: Vec<Vec<usize>> = rest.into_iter().map(|f| vec![f]).collect();
    let mut faces = merge(&open, &mut sources, &merged_indices(vertices));
    let mut topology = analyze_topology(vertices.len(), &faces);
    let mut rung = tolerance;
    while rung > 0.0 && rung <= 100.0 * tolerance {
        if let Some(remap) = weld(vertices, &faces, &topology.border, rung) {
            faces = merge(&faces, &mut sources, &remap);
            topology = analyze_topology(vertices.len(), &faces);
        }
        if topology.open_fraction < 0.5 {
            break;
        }
        rung *= 10.0;
    }
    let order: Vec<usize> = first_use(&faces, vec![true; vertices.len()]).collect();
    let mut compact = vec![0; vertices.len()];
    for (index, &v) in order.iter().enumerate() {
        compact[v] = index;
    }
    Shell {
        vertices: order.into_iter().map(|v| vertices[v]).collect(),
        faces: faces.iter().map(|face| face.map(|v| compact[v])).collect(),
        sources,
    }
}

fn merge(faces: &[Face], sources: &mut Vec<Vec<usize>>, remap: &[usize]) -> Vec<Face> {
    let (cleaned, groups) = cleaned_faces(faces, remap);
    *sources = groups
        .into_iter()
        .map(|group| {
            group
                .into_iter()
                .flat_map(|i| std::mem::take(&mut sources[i]))
                .collect()
        })
        .collect();
    cleaned
}

/// Border union roots and the cleaned point table follow the first
/// surviving corner of each selected vertex (`:441-451`).
fn first_use(faces: &[Face], mut selected: Vec<bool>) -> impl Iterator<Item = usize> {
    faces
        .iter()
        .flatten()
        .copied()
        .filter(move |&v| std::mem::take(&mut selected[v]))
}

/// Faces on an edge used by one triangle (`:229-232`).
pub(super) fn open_faces(faces: &[Face]) -> Vec<bool> {
    let mut uses = HashMap::new();
    let edges = |&[a, b, c]: &Face| [(a, b), (b, c), (c, a)].map(|(u, v)| (u.min(v), u.max(v)));
    for edge in faces.iter().flat_map(edges) {
        *uses.entry(edge).or_insert(0usize) += 1;
    }
    faces
        .iter()
        .map(|face| edges(face).iter().any(|edge| uses[edge] == 1))
        .collect()
}

struct Topology {
    border: Vec<usize>,
    open_fraction: f64,
}

fn analyze_topology(vertex_count: usize, faces: &[Face]) -> Topology {
    let mut uses = HashMap::new();
    for &[a, b, c] in faces {
        for (u, v) in [(a, b), (b, c), (c, a)] {
            *uses.entry((u.min(v), u.max(v))).or_insert(0usize) += 1;
        }
    }
    // Count single-use edges before deduplicating their endpoints (:239-241).
    let mut on_border = vec![false; vertex_count];
    let mut open = 0usize;
    for (&(u, v), &count) in &uses {
        if count == 1 {
            open += 1;
            on_border[u] = true;
            on_border[v] = true;
        }
    }
    let border = first_use(faces, on_border).collect();
    let open_fraction = if uses.is_empty() {
        0.0
    } else {
        open as f64 / uses.len() as f64
    };
    Topology {
        border,
        open_fraction,
    }
}

fn distance_squared(a: Vertex, b: Vertex) -> f64 {
    let delta = minus(a.map(f64::from), b.map(f64::from));
    dot(delta, delta)
}

fn radii(vertices: &[Vertex], faces: &[Face], tolerance: f64) -> Vec<f64> {
    let mut radius = vec![tolerance; vertices.len()];
    for &[a, b, c] in faces {
        for (u, v) in [(a, b), (b, c), (c, a)] {
            let cap = 0.25 * distance_squared(vertices[u], vertices[v]).sqrt();
            radius[u] = radius[u].min(cap);
            radius[v] = radius[v].min(cap);
        }
    }
    radius
}

type Cell = [i64; 3];

pub(super) fn neighbors([x, y, z]: Cell) -> impl Iterator<Item = Cell> {
    let adjacent = |c: i64| c.saturating_sub(1)..=c.saturating_add(1);
    adjacent(x)
        .flat_map(move |i| adjacent(y).flat_map(move |j| adjacent(z).map(move |k| [i, j, k])))
}

fn weld(
    vertices: &[Vertex],
    faces: &[Face],
    border: &[usize],
    tolerance: f64,
) -> Option<Vec<usize>> {
    if border.is_empty() {
        return None;
    }
    let radius = radii(vertices, faces, tolerance);
    let mut grid: HashMap<Cell, Vec<usize>> = HashMap::new();
    let mut parents: Vec<_> = (0..border.len()).collect();
    for (index, &v) in border.iter().enumerate() {
        let cell = vertices[v].map(|x| (f64::from(x) / tolerance).floor() as i64);
        for &other in neighbors(cell).filter_map(|n| grid.get(&n)).flatten() {
            let u = border[other];
            if distance_squared(vertices[u], vertices[v]) <= radius[u].min(radius[v]).powi(2) {
                union(&mut parents, index, other);
            }
        }
        grid.entry(cell).or_default().push(index);
    }
    if (0..border.len()).all(|i| find(&mut parents, i) == i) {
        return None;
    }
    let mut remap: Vec<_> = (0..vertices.len()).collect();
    for (index, &v) in border.iter().enumerate() {
        remap[v] = border[find(&mut parents, index)];
    }
    Some(remap)
}
