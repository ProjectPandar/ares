//! Calibration preparation (`Plater::calib_*`).

mod cornering;
mod flow_rate;
mod input_shaping;
mod max_flow;
mod pa;
mod pa_pattern;
mod retraction;
mod temperature;
mod vfa;

use crate::{CutFrame, CutPlacement, CutPlacementChoice, CutSeparate, PlaterSession, SliceError};

/// Calibration tower cuts keep the retained half oriented like `Plater::cut_horizontal`.
fn cut_calibration(
    session: &mut PlaterSession,
    target: (usize, usize),
    height: f64,
    keep: [bool; 2],
) -> Result<(), SliceError> {
    let placement = CutPlacement {
        upper: CutPlacementChoice::KeepOrientation,
        lower: CutPlacementChoice::KeepOrientation,
    };
    session.cut_horizontal(
        target,
        height,
        CutSeparate {
            keep,
            placement,
            keep_paint: false,
        },
    )
}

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
