//! Open cut plane section (`ObjectClipper::render_cut`, `GLGizmosCommon.cpp:313-341`).

use super::super::PlaterSession;
use crate::SliceError;
use crate::geometry::section_cut::{ClippingPlane, SectionCutOptions, cut_mesh};

/// What `ObjectClipper::render_cut` draws for the open cut plane.
#[derive(Clone, Debug, Default)]
pub struct CutSection {
    pub fill: Vec<f32>,
    pub contour: Vec<f32>,
}

impl PlaterSession {
    /// Section of every volume of the object under the open cut plane: optional dark fill
    /// triangles and the white 0.4 mm contour ring, both in world coordinates.
    pub fn cut_section(&self, fill: bool, from_below: bool) -> Result<CutSection, SliceError> {
        let edit = self
            .cut_plane
            .as_ref()
            .ok_or_else(|| SliceError::InvalidInput("cut plane is not open".into()))?;
        let rotation_normal = edit.normal();
        let normal = if from_below {
            [
                -rotation_normal[0],
                -rotation_normal[1],
                -rotation_normal[2],
            ]
        } else {
            rotation_normal
        };
        let offset =
            normal[0] * edit.center[0] + normal[1] * edit.center[1] + normal[2] * edit.center[2];
        let plane = ClippingPlane::new(normal, offset)?;
        if from_below && normal[2] < -0.99 && edit.center[2] < 0.0 {
            return Ok(CutSection::default());
        }
        let limiting = if from_below {
            None
        } else {
            Some(ClippingPlane::new([0.0, 0.0, 1.0], 0.001)?)
        };
        let source = self.project.objects().get(edit.object).ok_or_else(|| {
            SliceError::InvalidInput(format!("there is no object {}", edit.object))
        })?;
        let instance = source
            .instances()
            .get(edit.instance)
            .ok_or_else(|| SliceError::InvalidInput(format!("no instance {}", edit.instance)))?;
        let mut section = CutSection::default();
        for volume in source.volumes() {
            let world = instance.transform().then(volume.transform());
            let rows = *world.as_matrix();
            let mesh = volume.mesh();
            let cut = cut_mesh(
                mesh.vertices(),
                mesh.triangles(),
                rows,
                plane,
                SectionCutOptions {
                    limiting_plane: limiting,
                    fill,
                    contour_width: 0.4,
                },
            )?;
            for island in cut.islands {
                extend_triangles(&mut section.fill, island.triangles);
                extend_triangles(&mut section.contour, island.contour);
            }
        }
        Ok(section)
    }
}

fn extend_triangles(out: &mut Vec<f32>, triangles: Vec<[[f32; 3]; 3]>) {
    for triangle in triangles {
        for p in triangle {
            out.extend_from_slice(&p);
        }
    }
}
