use crate::SliceError;
use crate::project::raw_settings::ProjectSettingsRaw;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;
use std::collections::BTreeMap;

pub(in crate::project_slice::gcode_emit::tool_ordering::recommend::filament_group) fn apply_raw_options(
    raw: &ProjectSettingsRaw,
    config: &mut DynamicPrintConfig,
) -> Result<(), SliceError> {
    let raw_tokens = raw
        .iter()
        .collect::<Result<BTreeMap<_, _>, _>>()
        .map_err(SliceError::InvalidInput)?;
    for key in [
        "enable_filament_dynamic_map",
        "has_filament_switcher",
        "filament_is_mixed",
        "extruder_max_nozzle_count",
        "extruder_nozzle_stats",
    ] {
        let default = crate::option_definition(key)
            .expect("registered grouping option")
            .default_wire_value;
        config.set_deserialize_strict(
            key,
            raw_tokens
                .get(key)
                .and_then(Option::as_deref)
                .unwrap_or(default),
        )?;
    }
    Ok(())
}
