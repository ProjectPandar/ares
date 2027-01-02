//! Calibration preparation (`Plater::calib_*`).

mod flow_rate;
mod pa;
mod pa_pattern;
mod temperature;

use crate::{CutFrame, CutSeparate, PlaterSession, SliceError};

pub(super) fn option_token<T: serde::Serialize>(
    key: &str,
    value: &T,
) -> Result<String, SliceError> {
    crate::calibration::edits::object_token(key, value)
}

const IDENTITY_3X3: [f64; 9] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];

impl PlaterSession {
    /// `Plater::cut_horizontal` (Plater.cpp:17181-17198): the plane lies at the bed origin.
    fn cut_horizontal(
        &mut self,
        target: (usize, usize),
        z: f64,
        options: CutSeparate,
    ) -> Result<(), SliceError> {
        self.cut_with_frame(
            target,
            CutFrame {
                center: [0.0, 0.0, z],
                rotation: IDENTITY_3X3,
            },
            options,
        )
    }
}
