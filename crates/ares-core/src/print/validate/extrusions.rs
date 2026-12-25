//! `Print.cpp:1993-2011`: used-extruder and filament flow-ratio admission.
use crate::{Nullable, OrcaFloat, PrintValidationKind, ProjectSettings, SliceError, WarningLink};

fn invalid(
    settings: &ProjectSettings,
    message: String,
    plate: usize,
    link: Option<WarningLink>,
) -> SliceError {
    SliceError::Validate {
        kind: PrintValidationKind::Generic,
        message,
        plate_index: plate as u32,
        layer_height: f64::from(settings.process.object.layer_height.0 as f32),
        wall_loops: settings.process.region.wall_loops.0,
        sparse_infill_density: f64::from(settings.process.region.sparse_infill_density.0 as f32),
        validation: Box::new(crate::ValidationData::new(link)),
    }
}

pub(super) fn validate(
    settings: &ProjectSettings,
    used: &[usize],
    plate: usize,
) -> Result<(), SliceError> {
    if used.is_empty() {
        return Err(invalid(
            settings,
            "No extrusions under current settings.".to_owned(),
            plate,
            None,
        ));
    }
    let flow = &settings.filament.gcode.filament_flow_ratio;
    let self_index = &settings.project.preset.filament_self_index.0;
    for (column, value) in flow.iter().enumerate() {
        let filament_id = if self_index.len() == flow.len() {
            (self_index[column].0.wrapping_sub(1) as u32) as usize
        } else {
            column
        };
        if !used.binary_search(&filament_id).is_ok() {
            continue;
        }
        let ratio: f64 = match value {
            Nullable::Value(OrcaFloat(value)) => *value,
            Nullable::Nil => f64::NAN,
        };
        if ratio > 0.0 {
            continue;
        }
        return Err(invalid(
            settings,
            format!(
                "The flow ratio of filament {} must be greater than 0.",
                filament_id + 1
            ),
            plate,
            Some(WarningLink::option("filament_flow_ratio")),
        ));
    }
    Ok(())
}
