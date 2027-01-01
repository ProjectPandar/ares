//! `TextureToColor.cpp:614-650`: mesh repair and centroid colour resampling.

use crate::project::{
    export_stl::{RepairFailure, repair_volume},
    facets_annotation::closest_facet,
};

/// Repairs the mesh with `MeshRepair.cpp::repair_its` and resamples face
/// colours from the nearest original face. Returns false when the repair
/// fails; the caller keeps the unrepaired mesh, as the original does.
pub(super) fn repair_mesh(
    vertices: &mut Vec<[f32; 3]>,
    faces: &mut Vec<[u32; 3]>,
    face_colors: &mut Vec<[u8; 3]>,
) -> bool {
    let old_vertices = vertices.clone();
    let old_faces = faces.clone();
    let old_colors = face_colors.clone();
    let mut repaired_vertices = vertices.clone();
    let mut repaired_faces: Vec<[usize; 3]> = faces
        .iter()
        .map(|face| face.map(|vertex| vertex as usize))
        .collect();
    let repaired = match repair_volume(&mut repaired_vertices, &mut repaired_faces) {
        Ok(repaired) => repaired,
        Err(RepairFailure::NoVolume | RepairFailure::Unsupported(_)) => return false,
    };
    if repaired.is_none() {
        return true;
    }
    let new_faces: Vec<[u32; 3]> = repaired_faces
        .iter()
        .map(|face| face.map(|vertex| vertex as u32))
        .collect();
    let new_colors: Vec<[u8; 3]> = new_faces
        .iter()
        .map(|face| {
            let [a, b, c] = face.map(|vertex| repaired_vertices[vertex as usize]);
            let center = [
                (a[0] + b[0] + c[0]) / 3.0,
                (a[1] + b[1] + c[1]) / 3.0,
                (a[2] + b[2] + c[2]) / 3.0,
            ];
            old_colors[closest_facet(&old_vertices, &old_faces, center)]
        })
        .collect();
    *vertices = repaired_vertices;
    *faces = new_faces;
    *face_colors = new_colors;
    true
}
