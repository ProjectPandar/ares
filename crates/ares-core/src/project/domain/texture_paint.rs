//! Texture-slot painting on the existing facet selector (`GLGizmoTextureDisplacement.cpp`
//! `handle_snapshot_action_name`, `update_model_object`).

use super::{Project, ProjectVolumeType};
use crate::SliceError;
use crate::plater::{PaintBrushPress, PaintTool};
use crate::project::facets_annotation::{BrushCursor, BrushKind, FacetSelector};

fn texture_cursor(
    kind: BrushKind,
    press: &PaintBrushPress,
    camera: [f32; 3],
    trafo: crate::Transform3d,
) -> (usize, BrushCursor) {
    if let Some((previous_triangle, previous_hit)) = press.previous {
        let kind = if kind == BrushKind::Circle {
            BrushKind::Capsule2D
        } else {
            BrushKind::Capsule3D
        };
        (
            previous_triangle,
            BrushCursor::double(kind, (previous_hit, press.hit), camera, press.radius, trafo),
        )
    } else {
        (
            press.triangle,
            BrushCursor::single(kind, press.hit, camera, press.radius, trafo),
        )
    }
}

impl Project {
    pub(crate) fn texture_paint_selector(
        &self,
        (object, volume): (u32, u32),
        slot: u8,
    ) -> Result<FacetSelector, SliceError> {
        let part = self.texture_part(object, volume)?;
        if part.volume_type() != ProjectVolumeType::ModelPart || slot >= 8 {
            return Err(SliceError::InvalidInput("No such model part".into()));
        }
        FacetSelector::deserialize_limited_with_edge_limit(
            part.mesh(),
            &part.mesh().texture_displacement_facets[slot as usize],
            (1, 0.6),
        )
    }

    pub(crate) fn paint_texture_facets_selector(
        &self,
        (object, volume, triangle): (u32, u32, usize),
        (hit, fill, state): ([f32; 3], Option<f32>, u8),
        selector: &mut FacetSelector,
    ) -> Result<(), SliceError> {
        let part = self.texture_part(object, volume)?;
        if triangle >= part.mesh().triangles().len() {
            return Err(SliceError::InvalidInput("No such mesh triangle".into()));
        }
        selector.paint((triangle, hit), (fill, state));
        Ok(())
    }

    pub(crate) fn paint_texture_brush_selector(
        &self,
        (object, volume): (u32, u32),
        press: PaintBrushPress,
        selector: &mut FacetSelector,
    ) -> Result<(), SliceError> {
        let object_entry = self.texture_object(object)?;
        let instance_transform = object_entry
            .instances()
            .get(press.instance)
            .ok_or_else(|| SliceError::InvalidInput("No such instance".into()))?
            .transform();
        let part = self.texture_part(object, volume)?;
        if part.volume_type() != ProjectVolumeType::ModelPart {
            return Err(SliceError::InvalidInput("No such model part".into()));
        }
        if press.triangle >= part.mesh().triangles().len() {
            return Err(SliceError::InvalidInput("No such mesh triangle".into()));
        }
        let trafo = instance_transform.then(part.transform());
        let inverse = trafo
            .try_inverse_affine()
            .ok_or_else(|| SliceError::InvalidInput("Singular model transform".into()))?;
        let camera = inverse.transform_point(crate::Point3d::new(
            f64::from(press.camera[0]),
            f64::from(press.camera[1]),
            f64::from(press.camera[2]),
        ));
        let camera = [camera.x as f32, camera.y as f32, camera.z as f32];
        let highlight_angle = press.overhang_threshold_deg.map_or(0.0, |threshold| {
            if threshold > 0.0 {
                (threshold + 1.0).min(90.0)
            } else {
                0.0
            }
        });
        let up_direction = press.up_direction.unwrap_or([0.0, 0.0, 1.0]);
        match press.tool {
            PaintTool::Circle | PaintTool::Sphere => {
                let kind = if press.tool == PaintTool::Circle {
                    BrushKind::Circle
                } else {
                    BrushKind::Sphere
                };
                let (root, cursor) = texture_cursor(kind, &press, camera, trafo);
                selector.paint_patch_cursor(
                    root,
                    &cursor,
                    (
                        press.state,
                        highlight_angle,
                        Some(trafo.without_translation()),
                        up_direction,
                    ),
                );
            }
            PaintTool::SmartFill => selector.paint_smart_fill(
                press.triangle,
                (
                    press.smart_fill_angle,
                    press.state,
                    highlight_angle,
                    Some(trafo.without_translation()),
                    up_direction,
                ),
            ),
            PaintTool::Triangle | PaintTool::Fill | PaintTool::HeightRange => {
                return Err(SliceError::InvalidInput(
                    "Brush press requires Circle, Sphere or SmartFill".into(),
                ));
            }
        }
        Ok(())
    }

    pub(crate) fn commit_texture_paint_selector(
        &mut self,
        (object, volume): (u32, u32),
        slot: u8,
        selector: &FacetSelector,
    ) -> Result<bool, SliceError> {
        let part = self.texture_part_mut(object, volume)?;
        if part.volume_type() != ProjectVolumeType::ModelPart || slot >= 8 {
            return Err(SliceError::InvalidInput("No such model part".into()));
        }
        Ok(part.mesh_mut().texture_displacement_facets[slot as usize].set(selector.serialize()))
    }
}
