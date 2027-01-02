use super::{CutConnectorEntry, PlaterSession};
use crate::SliceError;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CutDowelShape {
    #[default]
    Square,
    Circle,
    Hexagon,
    Triangle,
}

/// A prismatic Dowel at bed XY on a horizontal cut or bed XYZ on a cut frame.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CutDowel<Center = [f64; 2]> {
    pub center: Center,
    pub radius: f32,
    pub depth_per_side: f32,
    pub radius_tolerance: f32,
    pub height_tolerance: f32,
    #[serde(default)]
    pub shape: CutDowelShape,
    #[serde(default)]
    pub z_angle: f32,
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
            || !(0.0..=180.0).contains(&f64::from(self.z_angle))
        {
            return Err(SliceError::InvalidInput(
                "the dowel needs a finite center, positive radius and depth, nonnegative tolerances, and zAngle in [0, 180] degrees"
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
        keep_paint: bool,
    ) -> Result<(), SliceError> {
        self.cut_connector_list(
            target,
            z,
            (&[CutConnectorEntry::Dowel(dowel)], "dowel"),
            keep_paint,
        )
    }

    /// Keeps both halves with two holes each, followed by two pins in input order.
    pub fn cut_with_dowels(
        &mut self,
        target: (usize, usize),
        z: f64,
        dowels: &[CutDowel],
        keep_paint: bool,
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
        self.cut_connector_list(target, z, (&entries, "dowel"), keep_paint)
    }
}
