//! `GLGizmoSimplify::apply_simplify` model changes: replace one volume's mesh with the collapse
//! result and clear painting on every volume of the object (`Plater::clear_before_change_mesh`).

use super::{Point3d, Project, ProjectMesh, ProjectVolume};
use crate::SliceError;

impl Project {
    /// Replaces volume `volume` of object `object` with the given f32 mesh. All support, seam,
    /// colour and fuzzy-skin painting of the object's volumes is cleared; returns whether any
    /// painting was removed. The volume's transform, name, settings, cut data and source
    /// provenance stay; repair statistics reset to the zeroed values of `TriangleMesh(its)`.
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
        let mut new_mesh = ProjectMesh::new(points, triangles.clone(), Vec::new());
        if keep_painting {
            let old = &working.mesh;
            let source_vertices: Vec<[f32; 3]> = old
                .vertices()
                .iter()
                .map(|point| [point.x as f32, point.y as f32, point.z as f32])
                .collect();
            let source_triangles = old.triangles().to_vec();
            let remap = |annotation: &crate::project::facets_annotation::FacetsAnnotation| {
                crate::project::facets_annotation::remap_painting(
                    annotation,
                    &source_vertices,
                    &source_triangles,
                    &vertices,
                    &triangles,
                )
            };
            new_mesh.supported_facets = remap(&old.supported_facets)?;
            new_mesh.seam_facets = remap(&old.seam_facets)?;
            new_mesh.mmu_segmentation_facets = remap(&old.mmu_segmentation_facets)?;
            new_mesh.fuzzy_skin_facets = remap(&old.fuzzy_skin_facets)?;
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
