//! Admission of unchanged multi-shell meshes and application of the
//! `resolve_shells` classification (`MeshRepair.cpp:952-971`): kept
//! shells rotate to the closing-halfedge anchor, reversed shells swap
//! corners, removed shells drop out, and surviving shells rebuild in
//! their original order (`MeshRepair.cpp:1167-1180`).
use super::super::points::Order;
use super::super::{cleaned_faces, merged_indices};
use super::{
    Classification, Face, SliceError, Vertex, build_shell, classify, closed_shell, cross_check,
    unsupported,
};

pub(in super::super) fn admit_unchanged(
    vertices: &[Vertex],
    faces: &mut Vec<Face>,
    components: &[Vec<usize>],
    order: &mut Order,
) -> Result<Vec<Vec<usize>>, SliceError> {
    let merged = merged_indices(vertices);
    let mut shells = Vec::with_capacity(components.len());
    for component in components {
        let original: Vec<Face> = component.iter().map(|&index| faces[index]).collect();
        let (cleaned, _) = cleaned_faces(&original, &merged)?;
        let shell = build_shell(vertices, &cleaned, false)?;
        if cleaned != original {
            if closed_shell(&original).is_some() {
                return Err(unsupported(
                    "STL repair cannot weld an already closed indexed shell",
                ));
            }
            return Err(unsupported(
                "STL repair requires unchanged shells in a multi-shell mesh",
            ));
        }
        shells.push(shell);
    }
    cross_check(vertices, &shells)?;
    let classification = classify(vertices, &shells, &vec![false; shells.len()])?;
    if classification.remove.contains(&true) || classification.reverse.contains(&true) {
        return Ok(rewrite(faces, components, &classification, order));
    }
    Ok((0..faces.len()).map(|index| vec![index]).collect())
}

fn rewrite(
    faces: &mut Vec<Face>,
    components: &[Vec<usize>],
    classification: &Classification,
    order: &mut Order,
) -> Vec<Vec<usize>> {
    let mut resolved = Vec::with_capacity(faces.len());
    let mut provenance = Vec::with_capacity(faces.len());
    for (index, component) in components.iter().enumerate() {
        if classification.remove[index] {
            continue;
        }
        let shell: Vec<Face> = component.iter().map(|&face| faces[face]).collect();
        order.taken(&shell);
        for &face_index in component {
            let mut face = faces[face_index];
            if classification.reverse[index] {
                face.swap(1, 2);
            } else {
                face.rotate_right(1);
            }
            resolved.push(face);
            provenance.push(vec![face_index]);
        }
    }
    *faces = resolved;
    provenance
}
