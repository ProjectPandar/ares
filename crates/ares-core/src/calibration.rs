//! Active-session calibration parameters (`calib.hpp:15-58`,
//! `Print.hpp:1348-1351,1588`, `Print.cpp:661-663`). They are caller state
//! handed to one slice; they are never serialized into a project.

pub(crate) mod edits;
pub(crate) mod temperature;
pub use edits::{CalibrationPresetEdit, CalibrationPresetEdits};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum CalibMode {
    #[default]
    None,
    PaLine,
    PaPattern,
    PaTower,
    AutoPaLine,
    FlowRate,
    TempTower,
    VolSpeedTower,
    VfaTower,
    RetractionTower,
    InputShapingFreq,
    InputShapingDamp,
    Cornering,
}

/// Calibration parameters (`calib.hpp:41-58`). Slice 1 supplies the
/// temperature fields and the PA tower step; later calibration slices add
/// their own fields alongside these.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CalibParams {
    pub mode: CalibMode,
    pub extruder_id: i32,
    pub start: f64,
    pub end: f64,
    pub step: f64,
    pub test_model: i32,
    pub nozzle_based_resize: bool,
}

impl Default for CalibParams {
    fn default() -> Self {
        Self {
            mode: CalibMode::None,
            extruder_id: 0,
            start: 0.0,
            end: 1.0,
            step: 0.1,
            test_model: 0,
            nozzle_based_resize: true,
        }
    }
}
