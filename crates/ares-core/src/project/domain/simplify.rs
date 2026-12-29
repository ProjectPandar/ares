//! `GLGizmoSimplify::apply_simplify` model changes: replace one volume's mesh with the collapse
//! result. Painting is cleared on every volume when `keep_painting` is off. When on, the worked
//! model part's non-empty mesh painting is saved and restored onto its new mesh; a non-model part
//! or empty mesh saves nothing, so `restore_painting(nullopt)` leaves the new mesh unpainted.

use super::{Point3d, Project, ProjectMesh, ProjectVolume, ProjectVolumeType};
use crate::SliceError;
use crate::project::facets_annotation::{FacetsAnnotation, remap_painting};

struct SavedPainting {
    supported: FacetsAnnotation,
    seam: FacetsAnnotation,
    mmu: FacetsAnnotation,
    fuzzy: FacetsAnnotation,
    vertices: Vec<[f32; 3]>,
    triangles: Vec<[u32; 3]>,
}

impl Project {
    /// Replaces volume `volume` of object `object` with the given f32 mesh. When `keep_painting`
    /// is off, all support, seam, colour and fuzzy-skin painting of the object's volumes is
    /// cleared; returns whether any painting was removed. When on, a model part with a non-empty
    /// mesh saves its painting before the mesh change and restores it after it, matching
    /// `GLGizmoSimplify.cpp:562-571` (`ModelVolume::save_painting` / `restore_painting`); other
    /// volumes and non-model/empty worked volumes keep their existing painting, while the worked
    /// volume's new mesh starts unpainted when `save_painting` returns nothing. The volume's
    /// transform, name, settings, cut data and source provenance stay; repair statistics reset to
    /// the zeroed values of `TriangleMesh(its)`.
    pub(crate) fn apply_simplified_mesh(
        &mut self,
        object: u32,
        volume: u32,
        mesh: crate::IndexedTriangleSet,
        keep_painting: bool,
    ) -> Result<bool, SliceError> {
        let crate::IndexedTriangleSet {
            vertices,
            indices: triangles,
        } = mesh;
        if indices_out_of_range(&triangles, vertices.len()) {
            return Err(SliceError::InvalidInput(
                "simplified triangle index is out of range".into(),
            ));
        }
        let object = self
            .objects
            .iter_mut()
            .find(|candidate| candidate.id() == object)
            .ok_or_else(|| SliceError::InvalidInput("No such object".into()))?;
        let volume_index = object
            .volumes
            .iter()
            .position(|candidate| candidate.id() == volume)
            .ok_or_else(|| SliceError::InvalidInput("No such volume".into()))?;
        let mut removed = false;
        if !keep_painting {
            for volume in &mut object.volumes {
                removed |= volume.mesh.clear_painting();
            }
        }
        let saved = if keep_painting
            && object.volumes[volume_index].volume_type == ProjectVolumeType::ModelPart
            && !object.volumes[volume_index].mesh.triangles().is_empty()
        {
            let old = &object.volumes[volume_index].mesh;
            Some(SavedPainting {
                supported: old.supported_facets.clone(),
                seam: old.seam_facets.clone(),
                mmu: old.mmu_segmentation_facets.clone(),
                fuzzy: old.fuzzy_skin_facets.clone(),
                vertices: old
                    .vertices()
                    .iter()
                    .map(|point| [point.x as f32, point.y as f32, point.z as f32])
                    .collect(),
                triangles: old.triangles().to_vec(),
            })
        } else {
            None
        };
        let points: Vec<Point3d> = vertices
            .iter()
            .map(|vertex| {
                Point3d::new(
                    f64::from(vertex[0]),
                    f64::from(vertex[1]),
                    f64::from(vertex[2]),
                )
            })
            .collect();
        let working: &mut ProjectVolume = &mut object.volumes[volume_index];
        let mut new_mesh = ProjectMesh::new(points, triangles, Vec::new());
        if let Some(saved) = saved {
            let new_triangles = new_mesh.triangles().to_vec();
            let remap = |source: &FacetsAnnotation| {
                remap_painting(
                    source,
                    &saved.vertices,
                    &saved.triangles,
                    &vertices,
                    &new_triangles,
                )
            };
            new_mesh.supported_facets = remap(&saved.supported)?;
            new_mesh.seam_facets = remap(&saved.seam)?;
            new_mesh.mmu_segmentation_facets = remap(&saved.mmu)?;
            new_mesh.fuzzy_skin_facets = remap(&saved.fuzzy)?;
        }
        working.replace_mesh(new_mesh);
        object.ensure_on_bed();
        // The reloaded input applies `import_instances`; keep them on the current placed pose.
        object.import_instances = object.instances.clone();
        Ok(removed)
    }
}

fn indices_out_of_range(triangles: &[[u32; 3]], vertex_count: usize) -> bool {
    triangles
        .iter()
        .flatten()
        .any(|&index| index as usize >= vertex_count)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAINTED: &[u8] =
        include_bytes!("../../../../../tests/parity/painted-beam/painted-split-beam-on.3mf");

    #[test]
    fn empty_mesh_with_old_painting_is_not_remapped() {
        let mut project = crate::load_project(PAINTED.to_vec()).unwrap();
        let object_id = project.objects[0].id();
        let volume_id = project.objects[0].volumes[0].id();
        let old = &project.objects[0].volumes[0].mesh;
        assert!(!old.mmu_segmentation_facets.mapping.is_empty());
        let mut empty = ProjectMesh::new(Vec::new(), Vec::new(), Vec::new());
        empty.mmu_segmentation_facets = old.mmu_segmentation_facets.clone();
        project.objects[0].volumes[0].mesh = empty;
        let simplified = crate::IndexedTriangleSet {
            vertices: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            indices: vec![[0, 1, 2]],
        };
        project
            .apply_simplified_mesh(object_id, volume_id, simplified, true)
            .unwrap();
        let mesh = &project.objects[0].volumes[0].mesh;
        assert_eq!(mesh.triangles().len(), 1);
        assert!(mesh.supported_facets.mapping.is_empty());
        assert!(mesh.seam_facets.mapping.is_empty());
        assert!(mesh.mmu_segmentation_facets.mapping.is_empty());
        assert!(mesh.fuzzy_skin_facets.mapping.is_empty());
    }
}
