//! Shell resolution after filling (`MeshRepair.cpp:900-971`), as
//! `repair_soup` applies it to every shell left after the per-unit
//! fill (:1145): the classification decides per shell whether it is
//! dropped or reversed to its target sign (:952-970), and the
//! decisions are applied here to the faces the planar fill produced.
//! Application mirrors the orient path (`orient.rs`): removed
//! shells drop out with their provenance group, reversed shells
//! swap their second and third corners and skip the
//! closing-halfedge rotation, kept shells rotate as before.

use super::{Face, OPEN_SHELL, Vertex, unsupported};

/// Resolve the filled shells over `filled` in place order: returns
/// the resolved faces (removed shells omitted) and the indices of
/// the kept filled components, aligned with the cleaned components
/// `plan_fill` assembled from. The classification entry checks
/// edge-pairing closure and the flat/self-intersection conditions
/// per shell.
pub(super) fn resolve_filled(
    vertices: &[Vertex],
    filled: &[Face],
) -> Result<(Vec<Face>, Vec<usize>), crate::SliceError> {
    let components = super::multi::partition(vertices.len(), filled);
    let shells: Vec<Vec<Face>> = components
        .iter()
        .map(|component| component.iter().map(|&index| filled[index]).collect())
        .collect();
    let classification = super::multi::classify_filled(vertices, &shells)?;
    let mut resolved = Vec::new();
    let mut kept = Vec::new();
    for (index, component) in components.iter().enumerate() {
        if classification.remove[index] {
            continue;
        }
        kept.push(index);
        for &face_index in component {
            let mut face = filled[face_index];
            if classification.reverse[index] {
                face.swap(1, 2);
            } else {
                face.rotate_right(1);
            }
            resolved.push(face);
        }
    }
    if resolved.is_empty() {
        return Err(unsupported(OPEN_SHELL));
    }
    Ok((resolved, kept))
}
