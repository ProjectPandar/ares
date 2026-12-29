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
        vertices: Vec<[f32; 3]>,
        triangles: Vec<[u32; 3]>,
    ) -> Result<bool, SliceError> {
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
        for volume in &mut object.volumes {
            removed |= volume.mesh.clear_painting();
        }
        let points = vertices
            .into_iter()
            .map(|vertex| {
                Point3d::new(
                    f64::from(vertex[0]),
                    f64::from(vertex[1]),
                    f64::from(vertex[2]),
                )
            })
            .collect();
        let working: &mut ProjectVolume = &mut object.volumes[volume_index];
        working.replace_mesh(ProjectMesh::new(points, triangles, Vec::new()));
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
