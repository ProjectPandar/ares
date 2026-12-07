use super::{CutFrame, CutOutput, CutPlane, PlaterSession};
use crate::{SliceError, project::Transform3d};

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
}

impl CutGroove {
    fn validate(self) -> Result<(), SliceError> {
        for (field, value, required) in [
            ("depth", self.depth, 1.0),
            ("width", self.width, 4.0),
            ("flapAngleDegrees", self.flap_angle_degrees, 60.0),
            ("grooveAngleDegrees", self.groove_angle_degrees, 0.0),
            ("depthTolerance", self.depth_tolerance, 0.1),
            ("widthTolerance", self.width_tolerance, 0.1),
        ] {
            if value != required {
                return Err(SliceError::InvalidInput(format!(
                    "Dovetail {field} must be {required}"
                )));
            }
        }
        Ok(())
    }
}

impl PlaterSession {
    /// Cuts one centered Dovetail groove with the fixed geometry in an identity frame.
    pub fn cut_with_groove(
        &mut self,
        target: (usize, usize),
        frame: CutFrame,
        groove: CutGroove,
    ) -> Result<(), SliceError> {
        groove.validate()?;
        let plane = CutPlane::from_frame(frame)?;
        if plane.rotation != Transform3d::IDENTITY {
            return Err(SliceError::InvalidInput(
                "a Dovetail cut requires an identity frame".into(),
            ));
        }
        self.cut_plane(target, &plane, CutOutput::Groove(groove))
    }
}
