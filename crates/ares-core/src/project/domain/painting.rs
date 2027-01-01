//! `Model.cpp:2177-2216`: `save_painting` / `restore_painting`, shared by
//! Fix Model, Split and Simplify (`GLGizmoSimplify.cpp:562-575`).

use super::{Point3d, ProjectMesh, ProjectVolume, ProjectVolumeType};
use crate::SliceError;
use crate::project::facets_annotation::{FacetsAnnotation, remap_painting};

/// `TriangleSelector::SavedPainting`: the source mesh and its four annotations.
#[derive(Clone)]
pub(crate) struct SavedPainting {
    vertices: Vec<[f32; 3]>,
    triangles: Vec<[u32; 3]>,
    supported: FacetsAnnotation,
    seam: FacetsAnnotation,
    mmu: FacetsAnnotation,
    fuzzy: FacetsAnnotation,
}

impl SavedPainting {
    pub(crate) fn translate(&mut self, shift: Point3d) {
        for vertex in &mut self.vertices {
            vertex[0] = (f64::from(vertex[0]) + shift.x) as f32;
            vertex[1] = (f64::from(vertex[1]) + shift.y) as f32;
            vertex[2] = (f64::from(vertex[2]) + shift.z) as f32;
        }
    }
}

impl ProjectVolume {
    /// `ModelVolume::save_painting` (`Model.cpp:2177-2189`): only a painted
    /// model-part with a non-empty mesh saves.
    pub(crate) fn save_painting(&self) -> Option<SavedPainting> {
        let mesh = self.mesh();
        if !mesh.has_painted_facets()
            || self.volume_type() != ProjectVolumeType::ModelPart
            || mesh.triangles().is_empty()
        {
            return None;
        }
        Some(SavedPainting {
            vertices: mesh
                .vertices()
                .iter()
                .map(|point| [point.x as f32, point.y as f32, point.z as f32])
                .collect(),
            triangles: mesh.triangles().to_vec(),
            supported: mesh.supported_facets.clone(),
            seam: mesh.seam_facets.clone(),
            mmu: mesh.mmu_segmentation_facets.clone(),
            fuzzy: mesh.fuzzy_skin_facets.clone(),
        })
    }
}

/// `ModelVolume::restore_painting(saved, keep_existing_paint=false)`
/// (`Model.cpp:2192-2216`): clear the four annotations, then spatially remap
/// each saved annotation to the target mesh translated by its `init_shift`.
/// Repair provenance, when present, remaps exact topology groups first.
pub(crate) fn restore_painting(
    target: &mut ProjectMesh,
    saved: Option<&SavedPainting>,
    target_shift: Point3d,
    provenance: Option<&[Vec<usize>]>,
) -> Result<(), SliceError> {
    target.supported_facets = FacetsAnnotation::default();
    target.seam_facets = FacetsAnnotation::default();
    target.mmu_segmentation_facets = FacetsAnnotation::default();
    target.fuzzy_skin_facets = FacetsAnnotation::default();
    let Some(saved) = saved else {
        return Ok(());
    };
    let target_vertices: Vec<[f32; 3]> = target
        .vertices()
        .iter()
        .map(|point| {
            [
                (point.x + target_shift.x) as f32,
                (point.y + target_shift.y) as f32,
                (point.z + target_shift.z) as f32,
            ]
        })
        .collect();
    let target_triangles = target.triangles().to_vec();
    let remap = |annotation: &FacetsAnnotation| -> Result<FacetsAnnotation, SliceError> {
        if let Some(remapped) = provenance.and_then(|groups| annotation.remap_onto(groups)) {
            return Ok(remapped);
        }
        if annotation.mapping.is_empty() && annotation.codes.is_empty() {
            return Ok(FacetsAnnotation::default());
        }
        remap_painting(
            annotation,
            &saved.vertices,
            &saved.triangles,
            &target_vertices,
            &target_triangles,
        )
    };
    target.supported_facets = remap(&saved.supported)?;
    target.seam_facets = remap(&saved.seam)?;
    target.mmu_segmentation_facets = remap(&saved.mmu)?;
    target.fuzzy_skin_facets = remap(&saved.fuzzy)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::{Point3d, ProjectMesh, ProjectVolume, ProjectVolumeType, Transform3d};
    use crate::project::facets_annotation::FacetsAnnotation;

    fn painted_volume(vertices: Vec<Point3d>, triangles: Vec<[u32; 3]>) -> ProjectVolume {
        let mut volume = ProjectVolume::new(
            String::new(),
            1,
            ProjectMesh::new(vertices, triangles, Vec::new()),
            Transform3d::IDENTITY,
            (
                String::new(),
                ProjectVolumeType::ModelPart,
                Default::default(),
                Transform3d::IDENTITY,
            ),
        );
        let mut facets = FacetsAnnotation::default();
        facets.mapping = vec![(0, 0)];
        facets.codes = vec![4];
        volume.mesh.supported_facets = facets;
        volume
    }

    #[test]
    fn save_painting_requires_non_empty_model_part_mesh() {
        let empty = painted_volume(Vec::new(), Vec::new());
        assert!(empty.save_painting().is_none());
        let nonempty = painted_volume(
            vec![
                Point3d::new(0.0, 0.0, 0.0),
                Point3d::new(1.0, 0.0, 0.0),
                Point3d::new(0.0, 1.0, 0.0),
            ],
            vec![[0, 1, 2]],
        );
        assert!(nonempty.save_painting().is_some());
    }
}
