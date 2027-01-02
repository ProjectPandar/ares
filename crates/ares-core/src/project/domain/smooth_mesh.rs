//! `ObjectList::smooth_mesh` model changes (`GUI_ObjectList.cpp:6608-6705`):
//! loop-subdivide the object's volumes (or the selected parts) and remap or clear painting.

use super::painting::restore_painting;
use super::{Point3d, Project, ProjectMesh};
use crate::{IndexedTriangleSet, SliceError};

fn record_smooth_notice(notice: &mut Option<String>, name: &str) {
    if notice.is_none() {
        *notice = Some(crate::plater::smooth_mesh_error_notice(name));
    }
}

impl Project {
    /// Subdivides every volume or the selected `volume` id of the object with scene id `object`.
    /// Returns the first error-notice text when a volume cannot be subdivided.
    pub(crate) fn smooth_mesh_volumes(
        &mut self,
        object: u32,
        volume: Option<u32>,
        keep_painting: bool,
    ) -> Result<Option<String>, SliceError> {
        let object_index = self
            .objects
            .iter()
            .position(|candidate| candidate.id() == object)
            .ok_or_else(|| SliceError::InvalidInput("No such object".into()))?;
        let item = &mut self.objects[object_index];
        let targets: Vec<usize> = match volume {
            Some(id) => vec![
                item.volumes
                    .iter()
                    .position(|candidate| candidate.id() == id)
                    .ok_or_else(|| SliceError::InvalidInput("No such volume".into()))?,
            ],
            None => (0..item.volumes.len()).collect(),
        };
        let mut notice = None;
        for index in targets {
            let target = &mut item.volumes[index];
            let input = IndexedTriangleSet {
                vertices: target
                    .mesh
                    .vertices()
                    .iter()
                    .map(|point| [point.x as f32, point.y as f32, point.z as f32])
                    .collect(),
                indices: target.mesh.triangles().to_vec(),
            };
            let smoothed = match crate::smooth_triangle_mesh(&input) {
                Ok(mesh) => mesh,
                Err(_) => {
                    record_smooth_notice(&mut notice, &target.name);
                    continue;
                }
            };
            let saved = if keep_painting {
                target.save_painting()
            } else {
                None
            };
            let points = smoothed
                .vertices
                .iter()
                .map(|vertex| {
                    Point3d::new(
                        f64::from(vertex[0]),
                        f64::from(vertex[1]),
                        f64::from(vertex[2]),
                    )
                })
                .collect();
            let mut mesh = ProjectMesh::new(points, smoothed.indices, Vec::new());
            restore_painting(
                &mut mesh,
                saved.as_ref(),
                Point3d::new(0.0, 0.0, 0.0),
                None,
                false,
            )?;
            target.replace_mesh(mesh);
        }
        item.ensure_on_bed();
        Ok(notice)
    }
}
