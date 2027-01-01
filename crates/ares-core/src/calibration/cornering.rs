//! Cornering calibration dialog metadata and validation
//! (`calib_dlg.cpp:1584-1770`).

use crate::GCodeFlavor;
use serde::Serialize;

const NOTE: &str = "Note: Lower values = sharper corners but slower speeds.";
const JUNCTION_DEVIATION_NOTE: &str = "Marlin 2 Junction Deviation detected:\nTo test Classic Jerk, set 'Maximum Junction Deviation' in Motion ability to 0.";
const CLASSIC_JERK_NOTE: &str = "Marlin 2 Classic Jerk detected:\nTo test Junction Deviation, set 'Maximum Junction Deviation' in Motion ability to a value > 0.";
const REPRAP_NOTE: &str =
    "RepRap detected: Jerk in mm/s.\nOrcaSlicer will convert the values to mm/min when necessary.";

pub(crate) const JUNCTION_DEVIATION_MAX_END: f64 = 0.3;
pub(crate) const JUNCTION_DEVIATION_WARNING: f64 = 0.25;
pub(crate) const JERK_MAX_END: f64 = 100.0;
pub(crate) const JERK_WARNING: f64 = 20.0;

fn uses_junction_deviation(flavor: GCodeFlavor, max_junction_deviation: f64) -> bool {
    flavor == GCodeFlavor::MarlinFirmware && max_junction_deviation > 0.0
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CorneringDialogInfo {
    pub start: String,
    pub end: String,
    pub units: &'static str,
    pub note: &'static str,
    pub secondary_note: Option<&'static str>,
    pub max_end: f64,
    pub warning_threshold: f64,
    pub junction_deviation: bool,
}

pub fn dialog_info(flavor: GCodeFlavor, max_junction_deviation: f64) -> CorneringDialogInfo {
    let junction_deviation = uses_junction_deviation(flavor, max_junction_deviation);
    let (start, end, units, max_end, warning_threshold) = if junction_deviation {
        (
            "0.000",
            "0.250",
            "mm",
            JUNCTION_DEVIATION_MAX_END,
            JUNCTION_DEVIATION_WARNING,
        )
    } else {
        ("1.000", "15.000", "mm/s", JERK_MAX_END, JERK_WARNING)
    };
    let secondary_note = match flavor {
        GCodeFlavor::MarlinFirmware if junction_deviation => Some(JUNCTION_DEVIATION_NOTE),
        GCodeFlavor::MarlinFirmware => Some(CLASSIC_JERK_NOTE),
        GCodeFlavor::RepRapFirmware => Some(REPRAP_NOTE),
        _ => None,
    };
    CorneringDialogInfo {
        start: start.to_owned(),
        end: end.to_owned(),
        units,
        note: NOTE,
        secondary_note,
        max_end,
        warning_threshold,
        junction_deviation,
    }
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CorneringValidation {
    pub error: Option<String>,
    pub warning: Option<String>,
}

/// `Cornering_Test_Dlg::on_start` (`calib_dlg.cpp:1727-1768`).
pub fn validation_message(
    flavor: GCodeFlavor,
    max_junction_deviation: f64,
    start: Option<f64>,
    end: Option<f64>,
) -> CorneringValidation {
    let junction_deviation = uses_junction_deviation(flavor, max_junction_deviation);
    let (max_end, warning_threshold) = if junction_deviation {
        (JUNCTION_DEVIATION_MAX_END, JUNCTION_DEVIATION_WARNING)
    } else {
        (JERK_MAX_END, JERK_WARNING)
    };
    let Some((start, end)) = start.zip(end) else {
        return CorneringValidation {
            error: Some(format!(
                "Please input valid values:\n(0 <= Cornering <= {max_end:.3})"
            )),
            warning: None,
        };
    };
    if start < 0.0 || end > max_end || start >= end {
        return CorneringValidation {
            error: Some(format!(
                "Please input valid values:\n(0 <= Cornering <= {max_end:.3})"
            )),
            warning: None,
        };
    }
    CorneringValidation {
        error: None,
        warning: (end > warning_threshold)
            .then(|| format!("NOTE: High values may cause Layer shift (>{warning_threshold:.3})")),
    }
}
