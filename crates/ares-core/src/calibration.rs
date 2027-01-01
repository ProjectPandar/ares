//! Active-session calibration parameters (`calib.hpp:15-58`,
//! `Print.hpp:1348-1351,1588`, `Print.cpp:661-663`). They are caller state
//! handed to one slice; they are never serialized into a project.

pub(crate) const EPSILON: f64 = 1e-4;

pub(crate) mod cornering;
pub(crate) mod edits;
pub(crate) mod flow_rate;
pub(crate) mod input_shaping;
pub(crate) mod max_flow;
pub(crate) mod pa_box;
pub(crate) mod pa_digits;
pub(crate) mod pa_draw;
pub(crate) mod pa_format;
pub(crate) mod pa_gcode;
pub(crate) mod pa_line;
pub(crate) mod pa_pattern;
pub(crate) mod pa_pattern_config;
pub(crate) mod pa_pattern_gcode;
pub(crate) mod retraction;
pub(crate) mod temperature;
pub(crate) mod vfa;
pub use cornering::{
    CorneringDialogInfo, CorneringValidation, dialog_info as cornering_dialog_info,
    validation_message as cornering_validation_message,
};
pub use edits::{CalibrationPresetEdit, CalibrationPresetEdits};
pub use input_shaping::{
    InputShapingDialogInfo, InputShapingValidation, dialog_info as input_shaping_dialog_info,
    input_shaper_type_names, input_shaper_types_for_flavor,
    validation_message as input_shaping_validation_message,
};
pub use vfa::{VfaAdjustment, VfaDialogParams, vfa_adjustment};

/// `Plater::calib_flowrate` arguments (`Plater.cpp:17394`): linear YOLO vs
/// percent, pass 1/2 and the top-surface infill pattern from the dialog.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FlowRateParams {
    pub linear: bool,
    pub pass: i32,
    pub pattern: crate::ProcessInfillPattern,
}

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
#[derive(Clone, Debug, PartialEq)]
pub struct CalibParams {
    pub mode: CalibMode,
    pub extruder_id: i32,
    pub start: f64,
    pub end: f64,
    pub step: f64,
    pub print_numbers: bool,
    pub freq_start_x: f64,
    pub freq_end_x: f64,
    pub freq_start_y: f64,
    pub freq_end_y: f64,
    pub shaper_type: String,
    pub accelerations: Vec<f64>,
    pub speeds: Vec<f64>,
    pub test_model: i32,
    pub vfa_layer_height: f64,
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
            print_numbers: false,
            freq_start_x: 0.0,
            freq_end_x: 1.0,
            freq_start_y: 0.0,
            freq_end_y: 1.0,
            shaper_type: String::new(),
            accelerations: Vec::new(),
            speeds: Vec::new(),
            test_model: 0,
            vfa_layer_height: 0.0,
            nozzle_based_resize: true,
        }
    }
}
