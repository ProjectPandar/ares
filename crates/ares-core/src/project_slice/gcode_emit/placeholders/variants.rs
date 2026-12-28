use super::value::{Config, Value};
use crate::project::effective_config::types::BoundedResolvedProjectConfig;

const FILAMENT_KEYS: [&str; 21] = [
    "filament_max_volumetric_speed",
    "filament_pre_cooling_temperature",
    "filament_pre_cooling_temperature_nc",
    "filament_cooling_before_tower",
    "nozzle_temperature_initial_layer",
    "nozzle_temperature",
    "first_layer_temperature",
    "pressure_advance",
    "enable_pressure_advance",
    "fan_min_speed",
    "fan_max_speed",
    "additional_cooling_fan_speed",
    "filament_minimal_purge_on_wipe_tower",
    "filament_multitool_ramming",
    "filament_multitool_ramming_volume",
    "filament_multitool_ramming_flow",
    "nozzle_temperature_range_low",
    "nozzle_temperature_range_high",
    "retraction_distances_when_cut",
    "flush_volumetric_speeds",
    "flush_temperatures",
];

/// `GCode::update_placeholder_parser_with_variant_params` (`GCode.cpp:10921-10989`):
/// one value per `filament_type` entry, read from that filament's variant column.
pub(super) fn remap_by_filament(config: &mut Config, resolved: &BoundedResolvedProjectConfig) {
    let count = resolved.views.full.filament.gcode.filament_type.0.len();
    if count == 0 {
        return;
    }
    let columns: Vec<_> = (0..count)
        .map(|filament| resolved.filament_config_index(filament))
        .collect();
    let identity = columns.iter().copied().eq(0..count);
    for key in FILAMENT_KEYS {
        let Some(source) = config.get(key) else {
            continue;
        };
        if identity && source.iter_list().len() == count {
            continue;
        }
        let Some(values) = columns
            .iter()
            .map(|&column| source.index(column).cloned())
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        config.insert(key, Value::List(values));
    }
}
