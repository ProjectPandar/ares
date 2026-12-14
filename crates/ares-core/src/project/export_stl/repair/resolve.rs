//! Shell resolution after the flat-shell drop
//! (`MeshRepair.cpp:900-971`), as `repair_soup` applies it to
//! every shell left after the per-unit fill and the flat cleanup
//! (:1117-1147): the classification decides per shell whether it
//! is dropped or reversed to its target sign (:952-970).
//! Application mirrors the orient path (`orient.rs`): removed
//! shells drop out with their provenance group, reversed shells
//! swap their second and third corners and skip the
//! closing-halfedge rotation, kept shells rotate as before.

use super::{Face, Vertex};

/// Resolve the admitted filled shells: runs the classification
/// over the survivor shells at `admitted` positions and returns
/// the resolved faces (removed shells omitted) with the
/// surviving filled-component positions, aligned with the
/// cleaned components `plan_fill` assembled from. An empty
/// result means every shell was dropped or removed; the caller
/// decides whether that is a refusal.
pub(super) fn resolve_admitted(
    vertices: &[Vertex],
    filled: &[Face],
    filled_components: &[Vec<usize>],
    admitted: &[usize],
) -> Result<(Vec<Face>, Vec<usize>), crate::SliceError> {
    let shells: Vec<Vec<Face>> = admitted
        .iter()
        .map(|&position| {
            filled_components[position]
                .iter()
                .map(|&index| filled[index])
                .collect()
        })
        .collect();
    let classification = super::multi::classify_filled(vertices, &shells)?;
    let mut resolved = Vec::new();
    let mut kept = Vec::new();
    for (slot, &position) in admitted.iter().enumerate() {
        if classification.remove[slot] {
            continue;
        }
        kept.push(position);
        for &face_index in &filled_components[position] {
            let mut face = filled[face_index];
            if classification.reverse[slot] {
                face.swap(1, 2);
            } else {
                face.rotate_right(1);
            }
            resolved.push(face);
        }
    }
    Ok((resolved, kept))
}
