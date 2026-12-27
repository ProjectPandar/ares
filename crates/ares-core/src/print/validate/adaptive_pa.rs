//! `Print.cpp:2970-2993`: adaptive pressure advance model warnings.

use crate::project_slice::gcode_emit::adaptive_pa::validation::{
    adaptive_pa_model_has_measurements, validate_adaptive_pa_model,
};
use crate::{ValidationWarning, project::effective_config::types::BoundedResolvedProjectConfig};

const NO_MEASUREMENTS: &str = concat!(
    "Adaptive pressure advance is enabled for one or more extruders, but no ",
    "measurements have been entered in their Adaptive Pressure Advance model."
);
const INVALID_VALUES: &str = concat!(
    "The Adaptive Pressure Advance model for one or more extruders may ",
    "contain invalid values."
);

pub(super) fn warnings(resolved: &BoundedResolvedProjectConfig) -> Option<ValidationWarning> {
    let settings = &resolved.views.full;
    let filament = &settings.filament.gcode;
    let used = &resolved.usage.supported_used_filaments;
    let last_used = *used.last()?;
    let model_values = &filament.adaptive_pressure_advance_model.0;
    let pa_columns = model_values
        .len()
        .max(last_used.checked_add(1).unwrap_or(usize::MAX));
    let self_index = &settings.project.preset.filament_self_index.0;
    let columns: Vec<usize> = if self_index.len() == pa_columns {
        (0..pa_columns)
            .filter(|&column| {
                let filament_id = self_index[column].0.wrapping_sub(1) as u32 as usize;
                used.binary_search(&filament_id).is_ok()
            })
            .collect()
    } else {
        // The binary search only accepts a column when its filament id is in `used`;
        // iterating `used` avoids a 2^32-column loop for the wrapped ToolChange sentinel.
        used.iter()
            .copied()
            .filter(|&slot| slot < pa_columns)
            .collect()
    };
    for column in columns {
        let adaptive =
            get_at(&filament.adaptive_pressure_advance.0, column).is_some_and(|value| value.0);
        let enabled =
            get_at(&filament.enable_pressure_advance.0, column).is_some_and(|value| value.0);
        if !adaptive || !enabled {
            continue;
        }
        let model = get_at(model_values, column).map_or("", String::as_str);
        if !adaptive_pa_model_has_measurements(model) {
            return Some(ValidationWarning::from_check(
                NO_MEASUREMENTS,
                Some("adaptive_pressure_advance_model"),
                None,
            ));
        }
        if validate_adaptive_pa_model(model).is_err() {
            return Some(ValidationWarning::from_check(
                INVALID_VALUES,
                Some("adaptive_pressure_advance_model"),
                None,
            ));
        }
    }
    None
}

fn get_at<T>(values: &[T], index: usize) -> Option<&T> {
    values.get(index).or_else(|| values.first())
}
