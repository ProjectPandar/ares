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

use crate::{CutPlacement, CutPlacementChoice, PlaterSession, SliceError};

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
    session.cut_with_placement(target, height, keep, placement)
}

pub(super) fn option_token<T: serde::Serialize>(
    key: &str,
    value: &T,
) -> Result<String, SliceError> {
    crate::calibration::edits::object_token(key, value)
}
