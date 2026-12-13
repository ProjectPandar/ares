//! Winding reorientation for the sliced repair route
//! (`MeshRepair.cpp:499-601` `orient_soup`).
//!
//! A closed soup whose faces run inconsistently is given the one
//! consistent orientation each connected part's area majority already
//! had: a parity assignment over twin edges decides which faces must
//! flip relative to their neighbours, and a per-part area vote decides
//! the global sign. The result is unique per part, so no CGAL
//! `orient_polygon_soup` fallback (`MeshRepair.cpp:255-263`) is needed
//! here; soups whose parity system conflicts keep the refusal. This
//! path is wired only into the sliced routes (see `exact_cleanup_sliced`);
//! every check failure returns the closed-shell refusal unchanged.
//! Returns the `cleaned_faces` provenance unchanged: a flip swaps two
//! corners of one face and the export rotation is cyclic, so every
//! output face still descends from exactly its cleaned-face sources.

use super::{
    Face, OPEN_SHELL, Vertex, cleaned_faces, closed_shell, cross, dot, find, merged_indices, minus,
    outward_convex, self_intersection, union, unsupported,
};

/// Reorient `faces` in place when the cleaned soup is closed, two-use
/// and inconsistently wound; every other shape refuses.
pub(super) fn orient_faces(
    vertices: &[Vertex],
    faces: &mut Vec<Face>,
) -> Result<Vec<Vec<usize>>, crate::SliceError> {
    let merged = merged_indices(vertices);
    let (cleaned, provenance) = cleaned_faces(faces, &merged)?;
    let Some(mut oriented) = orient_cleaned(vertices, &cleaned) else {
        return Err(unsupported(OPEN_SHELL));
    };
    let Some(used) = closed_shell(&oriented) else {
        return Err(unsupported(OPEN_SHELL));
    };
    let (convex, flat) = outward_convex(vertices, &oriented, used);
    if flat {
        return Err(unsupported(
            "STL repair requires an outward convex shell enclosing volume",
        ));
    }
    if !convex {
        let distinct = self_intersection::proper_intersecting_faces(vertices, &oriented);
        if distinct > 0 && 20 * distinct <= oriented.len() {
            return Err(unsupported(
                "STL repair requires a self-intersection-free shell",
            ));
        }
    }
    if oriented != *faces {
        if closed_shell(faces).is_some() {
            return Err(unsupported(
                "STL repair cannot weld an already closed indexed shell",
            ));
        }
        // CGAL's add_face records the closing halfedge; mirror the
        // existing weld path's rotation so exported order matches.
        for face in &mut oriented {
            face.rotate_right(1);
        }
        *faces = oriented;
    }
    Ok(provenance)
}

/// The `orient_soup` core over already cleaned faces: returns the
/// reoriented faces, or `None` when the soup is not one closed,
/// two-use, single-component part with a conflict-free parity
/// assignment and a non-zero area vote per part. A later combined
/// orient-then-fill slice calls this before hole filling.
pub(super) fn orient_cleaned(vertices: &[Vertex], faces: &[Face]) -> Option<Vec<Face>> {
    if faces.is_empty() || !one_component(vertices.len(), faces) {
        return None;
    }
    let twin = twin_corners(faces)?;
    let (flip, part_of, vote) = assign_parity(vertices, faces, &twin)?;
    let mut oriented = faces.to_vec();
    for (index, face) in oriented.iter_mut().enumerate() {
        if flip[index] != (vote[part_of[index]] < 0.0) {
            face.swap(1, 2);
        }
    }
    Some(oriented)
}

fn one_component(vertex_count: usize, faces: &[Face]) -> bool {
    let mut parents: Vec<_> = (0..vertex_count).collect();
    for &[a, b, c] in faces {
        union(&mut parents, a, b);
        union(&mut parents, a, c);
    }
    let root = find(&mut parents, faces[0][0]);
    faces.iter().all(|face| find(&mut parents, face[0]) == root)
}

/// Sorted edge uses (`MeshRepair.cpp:172-184`) paired into twins.
/// Every undirected edge must be used exactly twice.
fn twin_corners(faces: &[Face]) -> Option<Vec<Option<usize>>> {
    let mut uses: Vec<(usize, usize, usize)> = Vec::with_capacity(3 * faces.len());
    for (index, face) in faces.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (face[k], face[(k + 1) % 3]);
            uses.push((a.min(b), a.max(b), 3 * index + k));
        }
    }
    uses.sort_unstable();
    let mut twin = vec![None; 3 * faces.len()];
    let mut start = 0;
    while start < uses.len() {
        let mut end = start + 1;
        while end < uses.len() && uses[end].0 == uses[start].0 && uses[end].1 == uses[start].1 {
            end += 1;
        }
        if end - start != 2 {
            return None;
        }
        twin[uses[start].2] = Some(uses[start + 1].2);
        twin[uses[start + 1].2] = Some(uses[start].2);
        start = end;
    }
    Some(twin)
}

/// Seed-ordered stack assignment of flip parities with per-part area
/// votes (`MeshRepair.cpp:521-550`); `None` on conflict or zero vote.
fn assign_parity(
    vertices: &[Vertex],
    faces: &[Face],
    twin: &[Option<usize>],
) -> Option<(Vec<bool>, Vec<usize>, Vec<f64>)> {
    let mut flip: Vec<Option<bool>> = vec![None; faces.len()];
    let mut part_of = vec![0; faces.len()];
    let mut vote: Vec<f64> = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    for seed in 0..faces.len() {
        if flip[seed].is_some() {
            continue;
        }
        let part = vote.len();
        vote.push(0.0);
        flip[seed] = Some(false);
        stack.push(seed);
        while let Some(f) = stack.pop() {
            part_of[f] = part;
            let area = face_area(vertices, faces[f]);
            vote[part] += if flip[f] == Some(true) { -area } else { area };
            for k in 0..3 {
                visit_neighbour(faces, twin, (&mut flip, &mut stack), f, k)?;
            }
        }
    }
    if vote.iter().any(|value| {
        value.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater)
            && value.partial_cmp(&0.0) != Some(std::cmp::Ordering::Less)
    }) {
        return None;
    }
    Some((
        flip.into_iter().map(|value| value == Some(true)).collect(),
        part_of,
        vote,
    ))
}

/// One DFS step across corner `k` of face `f` (`MeshRepair.cpp:534-549`):
/// assigns the required parity to the twin face, or reports a conflict.
fn visit_neighbour(
    faces: &[Face],
    twin: &[Option<usize>],
    flip_stack: (&mut [Option<bool>], &mut Vec<usize>),
    f: usize,
    k: usize,
) -> Option<()> {
    let (flip, stack) = flip_stack;
    let n = twin[3 * f + k]?;
    let g = n / 3;
    let want = (flip[f] == Some(true)) ^ (faces[f][k] == faces[g][n % 3]);
    match flip[g] {
        None => {
            flip[g] = Some(want);
            stack.push(g);
            Some(())
        }
        Some(assigned) if assigned == want => Some(()),
        Some(_) => None,
    }
}

fn face_area(vertices: &[Vertex], face: Face) -> f64 {
    let [a, b, c] = face.map(|i| vertices[i].map(f64::from));
    let normal = cross(minus(b, a), minus(c, a));
    dot(normal, normal).sqrt() * 0.5
}
