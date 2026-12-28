//! Active-session calibration parameters (`calib.hpp:15-58`,
//! `Print.hpp:1348-1351,1588`, `Print.cpp:661-663`). They are caller state
//! handed to one slice; they are never serialized into a project.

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

/// Only the temperature tower's fields exist in slice 1. Later calibration
/// slices add their own fields alongside these.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CalibParams {
    pub mode: CalibMode,
    pub start: f64,
    pub end: f64,
}

impl Default for CalibParams {
    fn default() -> Self {
        Self {
            mode: CalibMode::None,
            start: 0.0,
            end: 1.0,
        }
    }
}
