//! Closed-shell takes for the sliced repair entry
//! (`MeshRepair.cpp:340-366`): parts of the cleaned soup that are
//! already closed, consistently wound and unpinched leave the soup
//! before the remainder is reoriented or filled, and precede the
//! repaired remainder in the output.
use super::{
    Face, OPEN_SHELL, SliceError, Vertex, cleaned_faces, closed_shell, merged_indices,
    outward_convex, self_intersection, unsupported,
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
    taken_provenance.extend(mapped);
    *faces = taken_faces;
    Ok(taken_provenance)
}
