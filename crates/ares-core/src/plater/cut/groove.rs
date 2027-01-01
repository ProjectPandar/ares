use super::{CutFrame, CutOutput, CutPlacement, CutPlacementChoice, CutPlane, PlaterSession};
use crate::SliceError;
use crate::project::{ProjectVolume, ProjectVolumeType, Transform3d};

/// One Dovetail cut with its groove geometry and After cut choices.
#[derive(Clone, Copy, Debug)]
pub struct CutGrooveCut {
    pub groove: CutGroove,
    pub keep: [bool; 2],
    pub placement: CutPlacement,
}

/// Slot width and validity of a Dovetail groove (`Cut::calculate_groove_width`, `has_valid_groove`).
#[derive(Clone, Copy, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CutGrooveMetrics {
    pub width: f64,
    pub valid: bool,
}

/// One Dovetail preview half: world-space triangles and its kind.
#[derive(Clone, Debug)]
pub struct CutGroovePreviewPart {
    pub positions: Vec<f32>,
    pub upper: bool,
    pub model_part: bool,
}

/// Dimensions and clearances in millimetres; angles in degrees.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CutGroove {
    pub depth: f64,
    pub width: f64,
    pub flap_angle_degrees: f64,
    pub groove_angle_degrees: f64,
    pub depth_tolerance: f64,
    pub width_tolerance: f64,
    #[serde(default = "default_count")]
    pub count: u32,
    #[serde(default = "default_gap")]
    pub gap: f64,
}

impl CutGroove {
    pub(crate) fn validate_count(self) -> Result<(), SliceError> {
        if !(1..=100).contains(&self.count) {
            return Err(SliceError::InvalidInput(
                "Dovetail Count must be in [1, 100]".into(),
            ));
        }
        Ok(())
    }

    pub(crate) fn validate_angles(self) -> Result<(), SliceError> {
        if !(30.0..=120.0).contains(&self.flap_angle_degrees) {
            return Err(SliceError::InvalidInput(
                "Dovetail flapAngleDegrees must be in [30, 120]".into(),
            ));
        }
        if !(0.0..=15.0).contains(&self.groove_angle_degrees) {
            return Err(SliceError::InvalidInput(
                "Dovetail grooveAngleDegrees must be in [0, 15]".into(),
            ));
        }
        Ok(())
    }

    pub(crate) fn validate_geometry(self, extent: [f64; 3]) -> Result<(), SliceError> {
        // GLGizmoCut3D::render_slider_two_input uses the transformed bounding box.
        let mean_size = (extent.into_iter().sum::<f64>() / 9.0) as f32;
        for (field, value) in [("depth", self.depth), ("width", self.width)] {
            if !value.is_finite() || !(1.0..=f64::from(mean_size)).contains(&value) {
                return Err(SliceError::InvalidInput(format!(
                    "Dovetail {field} must be in [1, {mean_size}]"
                )));
            }
        }
        for (field, tolerance, dimension) in [
            ("depthTolerance", self.depth_tolerance, self.depth),
            ("widthTolerance", self.width_tolerance, self.width),
        ] {
            let maximum = (0.3 * dimension as f32).min(1.5).min(0.5 * mean_size);
            if !(0.0..=f64::from(maximum)).contains(&tolerance) {
                return Err(SliceError::InvalidInput(format!(
                    "Dovetail {field} must be in [0, {maximum}]"
                )));
            }
        }
        // GLGizmoCut3D::has_valid_groove checks the flap width in float radians.
        let flaps_width = -2.0 * self.depth as f32 / self.flap_angle_radians().tan();
        if flaps_width > self.width as f32 {
            return Err(SliceError::InvalidInput(
                "the Dovetail flaps must fit within the groove width".into(),
            ));
        }
        Ok(())
    }

    pub(crate) fn flap_angle_radians(self) -> f32 {
        deg2rad(self.flap_angle_degrees)
    }

    pub(crate) fn groove_angle_radians(self) -> f32 {
        deg2rad(self.groove_angle_degrees)
    }
}

fn default_count() -> u32 {
    1
}

fn default_gap() -> f64 {
    10.0
}

fn deg2rad(degrees: f64) -> f32 {
    // Geometry.hpp::deg2rad<float> rounds the product before dividing.
    std::f32::consts::PI * degrees as f32 / 180.0
}

impl PlaterSession {
    /// Measures the slot width and validity of a Dovetail groove against the open cut plane's solid.
    pub fn cut_groove_metrics(
        &self,
        frame: CutFrame,
        groove: CutGroove,
    ) -> Result<CutGrooveMetrics, SliceError> {
        let edit = self
            .cut_plane
            .as_ref()
            .ok_or_else(|| SliceError::InvalidInput("cut plane is not open".into()))?;
        let plane = CutPlane::from_frame(frame)?;
        let object = self.project.objects().get(edit.object).ok_or_else(|| {
            SliceError::InvalidInput(format!("there is no object {}", edit.object))
        })?;
        let selected = object
            .instances()
            .get(edit.instance)
            .ok_or_else(|| SliceError::InvalidInput(format!("no instance {}", edit.instance)))?;
        let Some(volume) = object.volumes().first() else {
            return Ok(CutGrooveMetrics {
                width: 0.0,
                valid: false,
            });
        };
        let offset = selected
            .transform()
            .transform_point(crate::project::Point3d::new(0.0, 0.0, 0.0));
        let (from_cut, _) = plane.in_instance_frame(offset);
        let metrics = object.groove_metrics(selected, volume, from_cut, groove);
        Ok(CutGrooveMetrics {
            width: f64::from(metrics.width),
            valid: metrics.valid,
        })
    }

    /// Preview halves of the open Dovetail cut on a clone of the object; the session is untouched.
    pub fn cut_groove_preview(
        &self,
        frame: CutFrame,
        groove: CutGroove,
    ) -> Result<Vec<CutGroovePreviewPart>, SliceError> {
        groove.validate_count()?;
        groove.validate_angles()?;
        let edit = self
            .cut_plane
            .as_ref()
            .ok_or_else(|| SliceError::InvalidInput("cut plane is not open".into()))?;
        let plane = CutPlane::from_frame(frame)?;
        let source = self
            .project
            .objects()
            .get(edit.object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {}", edit.object)))?
            .clone();
        let volume_id = source.volumes().first().map_or(0, |volume| volume.id);
        let selected_transform = source
            .instances()
            .get(edit.instance)
            .ok_or_else(|| SliceError::InvalidInput(format!("no instance {}", edit.instance)))?
            .transform();
        let placements = CutOutput::placements(
            [true, true],
            CutPlacement {
                upper: CutPlacementChoice::KeepOrientation,
                lower: CutPlacementChoice::KeepOrientation,
            },
        );
        let replacements = source.cut(
            edit.instance,
            &plane,
            CutOutput::Groove(groove, placements),
            ((source.id(), volume_id, 0), false),
        )?;
        let normal = [frame.rotation[6], frame.rotation[7], frame.rotation[8]];
        let mut parts = Vec::new();
        for object in &replacements {
            for volume in object.volumes() {
                let center = volume
                    .paint_origin()
                    .unwrap_or(crate::project::Point3d::new(0.0, 0.0, 0.0));
                let world = selected_transform
                    .then(Transform3d::IDENTITY.pretranslated(center))
                    .then(volume.transform());
                let positions = volume_positions(volume, world);
                let side: f32 = positions
                    .chunks_exact(3)
                    .map(|p| {
                        (p[0] - frame.center[0] as f32) * normal[0] as f32
                            + (p[1] - frame.center[1] as f32) * normal[1] as f32
                            + (p[2] - frame.center[2] as f32) * normal[2] as f32
                    })
                    .sum();
                parts.push(CutGroovePreviewPart {
                    positions,
                    upper: side >= 0.0,
                    model_part: volume.volume_type() == ProjectVolumeType::ModelPart,
                });
            }
        }
        Ok(parts)
    }

    /// Cuts one Dovetail groove in a proper rotation frame with After cut choices.
    pub fn cut_with_groove(
        &mut self,
        target: (usize, usize),
        frame: CutFrame,
        cut: CutGrooveCut,
        keep_paint: bool,
    ) -> Result<(), SliceError> {
        let CutGrooveCut {
            groove,
            keep,
            placement,
        } = cut;
        groove.validate_count()?;
        groove.validate_angles()?;
        let plane = CutPlane::from_frame(frame)?;
        let placements = CutOutput::placements(keep, placement);
        self.cut_plane(
            target,
            &plane,
            CutOutput::Groove(groove, placements),
            keep_paint,
        )
    }
}

fn volume_positions(volume: &ProjectVolume, world: Transform3d) -> Vec<f32> {
    let vertices = volume.mesh().vertices();
    let mut positions = Vec::new();
    for triangle in volume.mesh().triangles() {
        for &index in triangle {
            let p = world.transform_point(vertices[index as usize]);
            positions.extend_from_slice(&[p.x as f32, p.y as f32, p.z as f32]);
        }
    }
    positions
}
