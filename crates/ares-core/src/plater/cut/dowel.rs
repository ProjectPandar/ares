use super::{CutConnectorEntry, CutConnectors, CutFrame, CutOutput, CutPlane, PlaterSession};
use crate::SliceError;

/// A square prismatic Dowel at bed XY on a horizontal cut or bed XYZ on a cut frame.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CutDowel<Center = [f64; 2]> {
    pub center: Center,
    pub radius: f32,
    pub depth_per_side: f32,
    pub radius_tolerance: f32,
    pub height_tolerance: f32,
}

impl<const N: usize> CutDowel<[f64; N]> {
    pub(super) fn validate(self) -> Result<(), SliceError> {
        let sizes = [
            self.radius,
            self.depth_per_side,
            self.radius_tolerance,
            self.height_tolerance,
            self.radius + self.radius_tolerance,
            2.0 * self.depth_per_side + self.height_tolerance,
        ];
        if !self.center.iter().all(|&value| (value as f32).is_finite())
            || !sizes
                .into_iter()
                .all(|value| value.is_finite() && value >= 0.0)
            || self.radius == 0.0
            || self.depth_per_side == 0.0
        {
            return Err(SliceError::InvalidInput(
                "the dowel needs a finite center, positive radius and depth, and nonnegative tolerances"
                    .into(),
            ));
        }
        Ok(())
    }
}

impl PlaterSession {
    /// Keeps both halves and makes a separate pin with one negative tool on each half.
    pub fn cut_with_dowel(
        &mut self,
        target: (usize, usize),
        z: f64,
        dowel: CutDowel,
    ) -> Result<(), SliceError> {
        self.cut_connector_list(target, z, &[CutConnectorEntry::Dowel(dowel)], "dowel")
    }

    /// Keeps both halves with two holes each, followed by two pins in input order.
    pub fn cut_with_dowels(
        &mut self,
        target: (usize, usize),
        z: f64,
        dowels: &[CutDowel],
    ) -> Result<(), SliceError> {
        let &[first, second] = dowels else {
            return Err(SliceError::InvalidInput(
                "the cut needs exactly two dowels".into(),
            ));
        };
        let entries = [
            CutConnectorEntry::Dowel(first),
            CutConnectorEntry::Dowel(second),
        ];
        self.cut_connector_list(target, z, &entries, "dowel")
    }

    /// Keeps both halves and a separate pin for a Dowel centered on the cut frame.
    pub fn cut_with_oriented_dowel(
        &mut self,
        target: (usize, usize),
        frame: CutFrame,
        dowel: CutDowel<[f64; 3]>,
    ) -> Result<(), SliceError> {
        dowel.validate()?;
        let plane = CutPlane::with_connector_center(frame, dowel.center, "dowel")?;
        self.cut_plane(
            target,
            &plane,
            CutOutput::Connectors(CutConnectors::OrientedDowel(dowel)),
        )
    }
}
