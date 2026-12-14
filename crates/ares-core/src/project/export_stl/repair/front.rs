//! Closed-shell takes for the sliced repair entry
//! (`MeshRepair.cpp:340-366`): parts of the cleaned soup that are
//! already closed, consistently wound and unpinched leave the soup
//! before the remainder is reoriented or filled, and precede the
//! repaired remainder in the output. The flat-shell drop
//! (`MeshRepair.cpp:1117-1125`) lives here too, so taken parts and
//! filled shells share one metric.
use std::collections::HashMap;

use super::{
    Face, OPEN_SHELL, SliceError, Vertex, cleaned_faces, closed_edges, closed_shell, cross, dot,
    merged_indices, minus, outward_convex, self_intersection, unsupported,
};

/// Take every closed part of the cleaned soup, repair the remainder
/// with the existing orient then planar attempts, and return faces
/// and provenance in original source numbering. On any failure the
/// inputs are restored and the caller falls through to its whole-soup
/// attempts.
pub(super) fn take_closed_repair(
    vertices: &mut Vec<Vertex>,
    faces: &mut Vec<Face>,
) -> Result<Vec<Vec<usize>>, SliceError> {
    let original_faces = faces.clone();
    let vertex_count = vertices.len();
    match take_closed_inner(vertices, faces, vertex_count) {
        Ok(provenance) => Ok(provenance),
        Err(error) => {
            *faces = original_faces;
            vertices.truncate(vertex_count);
            Err(error)
        }
    }
}

fn take_closed_inner(
    vertices: &mut Vec<Vertex>,
    faces: &mut Vec<Face>,
    vertex_count: usize,
) -> Result<Vec<Vec<usize>>, SliceError> {
    // A soup already closed over its own indices is left to the
    // existing paths, which refuse to weld it.
    if closed_shell(faces).is_some() {
        return Err(unsupported(OPEN_SHELL));
    }
    let merged = merged_indices(vertices);
    let (cleaned, provenance) = cleaned_faces(faces, &merged)?;
    let components = super::multi::partition(vertices.len(), &cleaned);
    let mut taken_faces: Vec<Face> = Vec::new();
    let mut taken_provenance: Vec<Vec<usize>> = Vec::new();
    let mut any_taken = false;
    let mut dropped_any = false;
    let mut remainder_sources: Vec<usize> = Vec::new();
    for component in &components {
        let shell: Vec<Face> = component.iter().map(|&index| cleaned[index]).collect();
        let orig_sources: Vec<usize> = component
            .iter()
            .flat_map(|&index| provenance[index].iter().copied())
            .collect();
        let Some(used) = closed_shell(&shell) else {
            remainder_sources.extend(orig_sources);
            continue;
        };
        any_taken = true;
        if shell_is_flat(vertices, &shell) {
            dropped_any = true;
            continue;
        }
        let (convex, flat) = outward_convex(vertices, &shell, used);
        if flat {
            return Err(unsupported(OPEN_SHELL));
        }
        if !convex {
            let distinct = self_intersection::proper_intersecting_faces(vertices, &shell);
            if distinct > 0 && 20 * distinct <= shell.len() {
                return Err(unsupported(OPEN_SHELL));
            }
        }
        let orig_shell: Vec<Face> = orig_sources.iter().map(|&index| faces[index]).collect();
        if closed_shell(&orig_shell).is_some() && shell != orig_shell {
            return Err(unsupported(OPEN_SHELL));
        }
        for &index in component {
            let mut face = cleaned[index];
            face.rotate_right(1);
            taken_faces.push(face);
            taken_provenance.push(provenance[index].clone());
        }
    }
    if !any_taken {
        return Err(unsupported(OPEN_SHELL));
    }
    if remainder_sources.is_empty() {
        // With nothing dropped the existing paths keep ownership of
        // all-closed soups (their shell classification decides
        // reversals); a drop is what makes this take the repair.
        if dropped_any && !taken_faces.is_empty() {
            *faces = taken_faces;
            return Ok(taken_provenance);
        }
        return Err(unsupported(OPEN_SHELL));
    }
    let remainder_faces: Vec<Face> = remainder_sources
        .iter()
        .map(|&index| faces[index])
        .collect();
    let mut rem = remainder_faces.clone();
    let rem_provenance = match super::orient::orient_faces(vertices, &mut rem) {
        Ok(provenance) => provenance,
        Err(_) => {
            vertices.truncate(vertex_count);
            rem = remainder_faces;
            super::planar::fill_planar_holes(vertices, &mut rem)?
        }
    };
    let mapped: Vec<Vec<usize>> = rem_provenance
        .iter()
        .map(|group| {
            group
                .iter()
                .map(|&position| remainder_sources[position])
                .collect()
        })
        .collect();
    taken_faces.extend(rem);
    if taken_faces.is_empty() {
        return Err(unsupported(OPEN_SHELL));
    }
    taken_provenance.extend(mapped);
    *faces = taken_faces;
    Ok(taken_provenance)
}

/// Every edge paired exactly twice in opposite directions, with no
/// minimum face count: the two-triangle shell a filled single
/// triangle produces is edge-closed here.
pub(super) fn edge_closed(faces: &[Face]) -> bool {
    let mut edges: HashMap<(usize, usize), Option<bool>> = HashMap::new();
    faces.iter().all(|&[a, b, c]| {
        [(a, b), (b, c), (c, a)]
            .into_iter()
            .all(|(from, to)| pair_once(&mut edges, from, to))
    })
}

fn pair_once(edges: &mut HashMap<(usize, usize), Option<bool>>, from: usize, to: usize) -> bool {
    if from == to {
        return false;
    }
    let forward = from < to;
    match edges.entry((from.min(to), from.max(to))) {
        std::collections::hash_map::Entry::Vacant(entry) => {
            entry.insert(Some(forward));
            true
        }
        std::collections::hash_map::Entry::Occupied(mut entry) => entry
            .get_mut()
            .take()
            .is_some_and(|previous| previous != forward),
    }
}

/// The flat-shell cutoff of `MeshRepair.cpp:1119-1122` with the
/// whole-input tolerance of :1079: fewer than four faces, or
/// `|signed volume| <= 0.1 * tolerance * area` over all vertices.
pub(super) fn shell_is_flat(vertices: &[Vertex], faces: &[Face]) -> bool {
    if faces.len() < 4 {
        return true;
    }
    let origin = vertices[faces[0][0]].map(f64::from);
    let mut area = 0.0;
    let mut volume = 0.0;
    for face in faces {
        let [a, b, c] = face.map(|i| vertices[i].map(f64::from));
        let normal = cross(minus(b, a), minus(c, a));
        area += dot(normal, normal).sqrt() * 0.5;
        volume += dot(normal, minus(a, origin)) / 6.0;
    }
    let diagonal = std::array::from_fn(|i| {
        let (min, max) = vertices
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(min, max), p| {
                (min.min(p[i]), max.max(p[i]))
            });
        f64::from(max) - f64::from(min)
    });
    let cutoff = 0.1 * (1e-4 * dot(diagonal, diagonal).sqrt()) * area;
    volume.abs() <= cutoff
}

/// Per-shell admission for filled shells: edge-closed shells that
/// are flat by the cutoff above are dropped (their component
/// positions are absent from the result) while siblings are kept;
/// every kept shell must also pass the closed-edge and
/// self-intersection checks of the single-shell path. Sign is
/// not judged here: inward shells pass on to the resolution
/// step that follows (`MeshRepair.cpp:952-971`). An empty result
/// means every shell was dropped.
pub(super) fn admitted_shells(
    vertices: &[Vertex],
    filled: &[Face],
    components: &[Vec<usize>],
) -> Result<Vec<usize>, SliceError> {
    let mut kept = Vec::with_capacity(components.len());
    for (position, component) in components.iter().enumerate() {
        let shell: Vec<Face> = component.iter().map(|&index| filled[index]).collect();
        if !edge_closed(&shell) {
            return Err(unsupported(OPEN_SHELL));
        }
        if shell_is_flat(vertices, &shell) {
            continue;
        }
        let Some(used) = closed_edges(&shell) else {
            return Err(unsupported(OPEN_SHELL));
        };
        let (convex, _) = outward_convex(vertices, &shell, used);
        if !convex {
            let distinct = self_intersection::proper_intersecting_faces(vertices, &shell);
            if distinct > 0 && 20 * distinct <= shell.len() {
                return Err(unsupported(
                    "STL repair requires a self-intersection-free shell",
                ));
            }
        }
        kept.push(position);
    }
    Ok(kept)
}
