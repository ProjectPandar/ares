//! Open cut plane section (`ObjectClipper::render_cut`, `GLGizmosCommon.cpp:313-341`).

use super::super::{PlaterSession, SinkingContour};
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
        let limiting = ClippingPlane::new([0.0, 0.0, 1.0], 0.001)?;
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
                    limiting_plane: Some(limiting),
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

    /// The 0.4 mm bed outline of an edited copy (`InstancesHider::on_update`/`render_cut`,
    /// `GLGizmosCommon.cpp:147-224`): every part, modifiers included, cut at z = -0.001.
    pub fn edited_bed_outline(
        &self,
        object: usize,
        instance: usize,
    ) -> Result<Vec<SinkingContour>, SliceError> {
        self.check(object, instance)?;
        let plane = ClippingPlane::new([0.0, 0.0, -1.0], f64::from(0.001_f32))?;
        let source = &self.project.objects()[object];
        let placed = source.instances()[instance].transform();
        let mut outlines = Vec::new();
        for (volume, part) in source.volumes().iter().enumerate() {
            let rows = *placed.then(part.transform()).as_matrix();
            let cut = cut_mesh(
                part.mesh().vertices(),
                part.mesh().triangles(),
                rows,
                plane,
                SectionCutOptions {
                    limiting_plane: None,
                    fill: false,
                    contour_width: 0.4,
                },
            )?;
            let mut vertices = Vec::new();
            for island in cut.islands {
                extend_triangles(&mut vertices, island.contour);
            }
            if !vertices.is_empty() {
                outlines.push(SinkingContour {
                    object,
                    volume,
                    instance,
                    vertices,
                });
            }
        }
        Ok(outlines)
    }
}

fn extend_triangles(out: &mut Vec<f32>, triangles: Vec<[[f32; 3]; 3]>) {
    for triangle in triangles {
        for p in triangle {
            out.extend_from_slice(&p);
        }
    }
}
