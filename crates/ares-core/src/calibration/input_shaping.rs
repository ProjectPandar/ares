//! Input shaping frequency/damping calibration arithmetic
//! (`Plater.cpp:17970-18103`, `GCode.cpp:6868-6890`).

use super::EPSILON;
use crate::GCodeFlavor;

/// `Plater.cpp:17988,17993`: minimum machine junction deviation/jerk.
pub(crate) const MIN_JUNCTION_DEVIATION: f64 = 0.25;
pub(crate) const KLIPPER_MIN_JERK: f64 = 5.0;
pub(crate) const OTHER_MIN_JERK: f64 = 10.0;

/// `Plater.cpp:17991`: jerk raised for Klipper is 5, otherwise 10.
pub(crate) fn min_jerk(flavor: GCodeFlavor) -> f64 {
    if flavor == GCodeFlavor::Klipper {
        KLIPPER_MIN_JERK
    } else {
        OTHER_MIN_JERK
    }
}

/// `Plater.cpp:1410-1422`: Marlin 2 with a positive junction deviation.
pub(crate) fn has_junction_deviation(flavor: GCodeFlavor, values: &[crate::OrcaFloat]) -> bool {
    flavor == GCodeFlavor::MarlinFirmware && values.first().is_some_and(|value| value.0 > 0.0)
}

/// `Plater.cpp:16774-16793`: belt counter-rotation is active (X/Y axis with
/// a non-zero angle).
pub(crate) fn belt_calibration_rotation(printer: &crate::PrinterOptions) -> bool {
    if !printer.remaining.belt_printer.0 {
        return false;
    }
    if !matches!(
        printer.remaining.belt_slice_rotation,
        crate::BeltRotationAxis::X | crate::BeltRotationAxis::Y
    ) {
        return false;
    }
    let radians = -printer.remaining.belt_slice_rotation_angle.0 * std::f64::consts::PI / 180.0;
    radians.abs() > EPSILON
}

use serde::Serialize;

use crate::options::InputShaperType;

/// `input_shaper_types_for_flavor` (`Tab.cpp:6649-6683`): the shaper types
/// the printer settings row offers for a flavor, including `Disable`.
pub fn input_shaper_types_for_flavor(flavor: GCodeFlavor) -> Vec<InputShaperType> {
    match flavor {
        GCodeFlavor::Klipper => vec![
            InputShaperType::Default,
            InputShaperType::Zv,
            InputShaperType::Mzv,
            InputShaperType::Zvd,
            InputShaperType::Ei,
            InputShaperType::TwoHumpEi,
            InputShaperType::ThreeHumpEi,
            InputShaperType::Disable,
        ],
        GCodeFlavor::RepRapFirmware => vec![
            InputShaperType::Default,
            InputShaperType::Mzv,
            InputShaperType::Zvd,
            InputShaperType::Zvdd,
            InputShaperType::Zvddd,
            InputShaperType::Ei2,
            InputShaperType::Ei3,
            InputShaperType::Daa,
            InputShaperType::Disable,
        ],
        GCodeFlavor::MarlinFirmware => vec![InputShaperType::Zv, InputShaperType::Disable],
        _ => vec![InputShaperType::Default, InputShaperType::Disable],
    }
}

/// `calib_dlg.cpp:85-114` (`get_shaper_type_values`): flavor's allowed
/// types with `Disable` skipped, falling back to `Default`.
pub fn input_shaper_type_names(flavor: GCodeFlavor, include_disable: bool) -> Vec<String> {
    let mut values: Vec<String> = input_shaper_types_for_flavor(flavor)
        .into_iter()
        .filter(|kind| include_disable || *kind != InputShaperType::Disable)
        .map(|kind| kind.as_str().to_owned())
        .collect();
    if values.is_empty() {
        values.push("Default".to_owned());
    }
    values
}

pub fn dialog_shaper_types(flavor: GCodeFlavor) -> Vec<String> {
    input_shaper_type_names(flavor, false)
}

/// `calib_dlg.cpp:1191-1211,1410-1432`: the firmware compatibility note.
pub fn firmware_note(flavor: GCodeFlavor, damping: bool) -> &'static str {
    match flavor {
        GCodeFlavor::MarlinFirmware | GCodeFlavor::MarlinLegacy => {
            "Marlin version => 2.1.2\nFixed-Time motion not yet implemented."
        }
        GCodeFlavor::Klipper => "Klipper version => 0.9.0",
        GCodeFlavor::RepRapFirmware => {
            "RepRapFirmware version => 3.4.0\nCheck your firmware documentation for supported shaper types."
        }
        _ if damping => "Check firmware compatibility.",
        _ => "Please ensure the selected type is compatible with your firmware version.",
    }
}

/// Dialog constants the page reads instead of keeping its own copy.
pub const FREQUENCY_MIN: f64 = 0.0;
pub const FREQUENCY_MAX: f64 = 500.0;
pub const DAMPING_MIN: f64 = 0.0;
pub const DAMPING_MAX: f64 = 1.0;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InputShapingDialogInfo {
    pub shaper_types: Vec<String>,
    pub firmware_note: &'static str,
    pub reprap_firmware: bool,
    pub frequency_min: f64,
    pub frequency_max: f64,
    pub damping_min: f64,
    pub damping_max: f64,
}

pub fn dialog_info(flavor: GCodeFlavor, damping: bool) -> InputShapingDialogInfo {
    InputShapingDialogInfo {
        shaper_types: dialog_shaper_types(flavor),
        firmware_note: firmware_note(flavor, damping),
        reprap_firmware: flavor == GCodeFlavor::RepRapFirmware,
        frequency_min: FREQUENCY_MIN,
        frequency_max: FREQUENCY_MAX,
        damping_min: DAMPING_MIN,
        damping_max: DAMPING_MAX,
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct InputShapingValidation {
    pub damping: bool,
    pub reprap: bool,
    pub freq_start_x: Option<f64>,
    pub freq_end_x: Option<f64>,
    pub freq_start_y: Option<f64>,
    pub freq_end_y: Option<f64>,
    pub start: Option<f64>,
    pub end: Option<f64>,
}

/// `on_start` checks (`calib_dlg.cpp:1318-1354,1524-1552`) with the original
/// messages; `None` values mean a field failed numeric parsing.
pub fn validation_message(input: InputShapingValidation) -> Option<&'static str> {
    let InputShapingValidation {
        damping,
        reprap,
        freq_start_x,
        freq_end_x,
        freq_start_y,
        freq_end_y,
        start,
        end,
    } = input;
    if damping {
        let (Some(x), Some(y), Some(start), Some(end)) = (
            freq_start_x,
            if reprap { freq_start_x } else { freq_start_y },
            start,
            end,
        ) else {
            return Some("Please input valid values:\n(0 < Freq < 500)");
        };
        if x < FREQUENCY_MIN || x > FREQUENCY_MAX || y < FREQUENCY_MIN || y > FREQUENCY_MAX {
            return Some("Please input valid values:\n(0 < Freq < 500)");
        }
        if start < DAMPING_MIN || end > DAMPING_MAX || start >= end {
            return Some(
                "Please input a valid damping factor (0 <= DampingStart < DampingEnd <= 1)",
            );
        }
        return None;
    }
    let (Some(x_start), Some(x_end), Some(y_start), Some(y_end), Some(damp)) = (
        freq_start_x,
        freq_end_x,
        if reprap { freq_start_x } else { freq_start_y },
        if reprap { freq_end_x } else { freq_end_y },
        start,
    ) else {
        return Some("Please input valid values:\n(0 < FreqStart < FreqEnd < 500)");
    };
    if x_start < FREQUENCY_MIN
        || x_end > FREQUENCY_MAX
        || y_start < FREQUENCY_MIN
        || y_end > FREQUENCY_MAX
        || x_start >= x_end
        || (!reprap && y_start >= y_end)
    {
        return Some("Please input valid values:\n(0 < FreqStart < FreqEnd < 500)");
    }
    if damp < DAMPING_MIN || damp >= DAMPING_MAX {
        return Some("Please input a valid damping factor (0 < Damping/zeta factor <= 1)");
    }
    None
}
