//! Border welding on the remainder before repair units are formed
//! (`MeshRepair.cpp:455-497,1080-1103`).

use std::collections::HashMap;

use super::{Face, SliceError, Vertex, cleaned_faces, dot, find, merged_indices, minus, union};

pub(super) struct Soup {
    pub faces: Vec<Face>,
    pub provenance: Vec<Vec<usize>>,
    pub welded_vertices: usize,
}

pub(super) fn clean(vertices: &[Vertex], faces: &[Face]) -> Result<Soup, SliceError> {
    let (faces, provenance) = cleaned_faces(faces, &merged_indices(vertices))?;
    let mut soup = Soup {
        faces,
        provenance,
        welded_vertices: 0,
    };
    let tolerance = super::front::soup_tolerance(vertices);
    let mut topology = analyze_topology(vertices.len(), &soup.faces);
    let mut rung = tolerance;
    while rung > 0.0 && rung <= 100.0 * tolerance {
        if let Some((remap, welded)) = weld(vertices, &soup.faces, &topology.border, rung) {
            soup.welded_vertices += welded;
            let (cleaned, groups) = cleaned_faces(&soup.faces, &remap)?;
            soup.provenance = groups
                .into_iter()
                .map(|group| {
                    group
                        .into_iter()
                        .flat_map(|i| std::mem::take(&mut soup.provenance[i]))
                        .collect()
                })
                .collect();
            soup.faces = cleaned;
            topology = analyze_topology(vertices.len(), &soup.faces);
        }
        if topology.open_fraction < 0.5 {
            break;
        }
        rung *= 10.0;
    }
    Ok(soup)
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
    // clean_soup compacts points in first-use order (:441-452). Retain
    // that order for union roots while keeping the loader's vertex IDs.
    let border = faces
        .iter()
        .flatten()
        .copied()
        .filter(|&v| std::mem::take(&mut on_border[v]))
        .collect();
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
) -> Option<(Vec<usize>, usize)> {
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
    let welded = (0..border.len())
        .filter(|&i| find(&mut parents, i) != i)
        .count();
    if welded == 0 {
        return None;
    }
    let mut remap: Vec<_> = (0..vertices.len()).collect();
    for (index, &v) in border.iter().enumerate() {
        remap[v] = border[find(&mut parents, index)];
    }
    Some((remap, welded))
}
