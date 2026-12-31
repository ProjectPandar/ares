//! Facet-painting brush edits per channel (`GLGizmoPainterBase` subclasses at
//! v2.5.0 `40ecc66f7`): one press's `update_model_object` and "Erase all".

use super::{PaintChannel, Project, ProjectVolume, ProjectVolumeType};
use crate::{
    Point3d, SliceError,
    plater::{PaintBrushPress, PaintEdits, PaintTool},
    project::facets_annotation::{BrushCursor, BrushKind, FacetSelector, FacetsAnnotation},
};

fn brush_cursor(
    kind: BrushKind,
    press: &PaintBrushPress,
    camera: [f32; 3],
    trafo: crate::Transform3d,
) -> (usize, BrushCursor) {
    let Some((previous_triangle, previous_hit)) = press.previous else {
        return (
            press.triangle,
            BrushCursor::single(kind, press.hit, camera, press.radius, trafo),
        );
    };
    let kind = if kind == BrushKind::Circle {
        BrushKind::Capsule2D
    } else {
        BrushKind::Capsule3D
    };
    (
        previous_triangle,
        BrushCursor::double(kind, (previous_hit, press.hit), camera, press.radius, trafo),
    )
}

impl ProjectVolume {
    /// `ModelVolume::is_*_painted` (`Model.hpp:1153-1156`).
    pub fn is_painted(&self, channel: PaintChannel) -> bool {
        !self.mesh.paint_annotation(channel).mapping.is_empty()
    }

    /// `ModelVolume::is_mm_painted_everywhere` (Model.cpp:3180-3186).
    pub(crate) fn is_mm_painted_everywhere(&self) -> bool {
        let paint = self.mesh.paint_annotation(PaintChannel::Color);
        paint.mapping.len() == self.mesh.triangles().len() && !paint.used_states()[0]
    }

    /// The channel painting's `ObjectWithTimestamp::timestamp`.
    pub fn paint_timestamp(&self, channel: PaintChannel) -> u64 {
        self.mesh.paint_annotation(channel).timestamp()
    }

    /// `ModelVolume::is_mm_painted` (Model.hpp:1155).
    pub fn is_mm_painted(&self) -> bool {
        self.is_painted(PaintChannel::Color)
    }
    pub fn mmu_segmentation_timestamp(&self) -> u64 {
        self.paint_timestamp(PaintChannel::Color)
    }

    /// Texture-displacement paint timestamp of `slot` 0..7 (0 when none).
    pub fn texture_displacement_timestamp(&self, slot: usize) -> u64 {
        self.mesh
            .texture_displacement_facets
            .get(slot)
            .map_or(0, |annotation| annotation.timestamp())
    }

    /// Whether this model part has texture-displacement paint on `slot` 0..7.
    pub fn is_texture_displacement_painted(&self, slot: usize) -> bool {
        self.mesh
            .texture_displacement_facets
            .get(slot)
            .is_some_and(|annotation| !annotation.mapping.is_empty())
    }

    /// `FacetsAnnotation::get_triangle_as_string` (`Model.cpp:4138-4161`) for every mesh triangle, empty when none.
    pub fn painted_triangle_strings(&self, channel: PaintChannel) -> Vec<String> {
        let annotation = self.mesh.paint_annotation(channel);
        (0..self.mesh.triangles().len())
            .map(|triangle| annotation.triangle_as_string(triangle).unwrap_or_default())
            .collect()
    }
}

impl Project {
    fn model_part(&self, object: u32, volume: u32) -> Result<&ProjectVolume, SliceError> {
        self.objects
            .iter()
            .find(|candidate| candidate.id == object)
            .and_then(|object| {
                object
                    .volumes
                    .iter()
                    .find(|candidate| candidate.id == volume)
            })
            .filter(|part| part.volume_type == ProjectVolumeType::ModelPart)
            .ok_or_else(|| SliceError::InvalidInput("No such model part".into()))
    }

    /// Loads the live selector for model part `volume` of `object` on `channel`, with the channel's initial edge
    /// limit. `PlaterSession` keeps it until the painting tool closes, as `GLGizmoPainterBase` keeps one
    /// `TriangleSelector` per model part while the gizmo is open.
    pub(crate) fn paint_selector(
        &self,
        (object, volume): (u32, u32),
        channel: PaintChannel,
    ) -> Result<FacetSelector, SliceError> {
        let part = self.model_part(object, volume)?;
        let edge_limit = if channel == PaintChannel::Color {
            0.2
        } else {
            0.6
        };
        FacetSelector::deserialize_limited_with_edge_limit(
            &part.mesh,
            part.mesh.paint_annotation(channel),
            (channel.max_state(), edge_limit),
        )
    }

    /// One pointer press on mesh triangle `triangle` of model part `volume`: `bucket_fill_select_triangles`
    /// (propagating with a `fill` angle) and `seed_fill_apply_on_triangles(state)` into the live selector.
    pub(crate) fn paint_facets_selector(
        &self,
        (object, volume, triangle): (u32, u32, usize),
        (hit, fill, state): ([f32; 3], Option<f32>, u8),
        selector: &mut FacetSelector,
    ) -> Result<(), SliceError> {
        let part = self.model_part(object, volume)?;
        if triangle >= part.mesh.triangles().len() {
            return Err(SliceError::InvalidInput("No such mesh triangle".into()));
        }
        selector.paint((triangle, hit), (fill, state));
        Ok(())
    }

    /// One Circle/Sphere/SmartFill press (`GLGizmoPainterBase::gizmo_event`) into the live selector.
    pub(crate) fn paint_brush_selector(
        &self,
        (object, volume): (u32, u32),
        press: PaintBrushPress,
        selector: &mut FacetSelector,
    ) -> Result<(), SliceError> {
        let object = self
            .objects
            .iter()
            .find(|candidate| candidate.id == object)
            .ok_or_else(|| SliceError::InvalidInput("No such object".into()))?;
        let instance_transform = object
            .instances
            .get(press.instance)
            .ok_or_else(|| SliceError::InvalidInput("No such instance".into()))?
            .transform();
        let part = object
            .volumes
            .iter()
            .find(|candidate| candidate.id == volume)
            .filter(|part| part.volume_type == ProjectVolumeType::ModelPart)
            .ok_or_else(|| SliceError::InvalidInput("No such model part".into()))?;
        if press.triangle >= part.mesh.triangles().len() {
            return Err(SliceError::InvalidInput("No such mesh triangle".into()));
        }
        let trafo = instance_transform.then(part.transform);
        let inverse = trafo
            .try_inverse_affine()
            .ok_or_else(|| SliceError::InvalidInput("Singular model transform".into()))?;
        let camera = inverse.transform_point(Point3d::new(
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
                let (root, cursor) = brush_cursor(kind, &press, camera, trafo);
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

    /// Stroke end (`GLGizmoPainterBase::update_model_object`): serialises the live selector into the part's
    /// annotation and records the edit when it changed.
    pub(crate) fn commit_paint_selector(
        &mut self,
        (object, volume): (u32, u32),
        channel: PaintChannel,
        selector: &FacetSelector,
        paint_edits: &mut PaintEdits,
    ) -> Result<(), SliceError> {
        let part = self
            .objects
            .iter_mut()
            .find(|candidate| candidate.id == object)
            .and_then(|object| {
                object
                    .volumes
                    .iter_mut()
                    .find(|candidate| candidate.id == volume)
            })
            .filter(|part| part.volume_type == ProjectVolumeType::ModelPart)
            .ok_or_else(|| SliceError::InvalidInput("No such model part".into()))?;
        let paint = part.mesh.paint_annotation_mut(channel);
        if paint.set(selector.serialize()) {
            paint_edits.insert((object, volume, channel), paint.clone());
        }
        Ok(())
    }

    /// "Erase all": every model part's selector reset on `channel`, then `update_model_object` `set`s each
    /// part's painting; a changed painting is recorded.
    pub(crate) fn erase_paint(
        &mut self,
        id: u32,
        channel: PaintChannel,
        paint_edits: &mut PaintEdits,
    ) {
        let Some(object) = self.objects.iter_mut().find(|object| object.id == id) else {
            return;
        };
        for volume in object
            .volumes
            .iter_mut()
            .filter(|volume| volume.volume_type == ProjectVolumeType::ModelPart)
        {
            // A reset `TriangleSelector` serializes to an empty painting.
            let paint = volume.mesh.paint_annotation_mut(channel);
            if paint.set(FacetsAnnotation::default()) {
                paint_edits.insert((id, volume.id, channel), paint.clone());
            }
        }
    }
}
