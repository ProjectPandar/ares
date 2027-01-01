use crate::geometry::{CoordinateScale, Polygon};
use crate::options::BedExcludeVolumeMode;
use crate::{DynamicPrintConfig, encode_config_value_by_key};

use super::{Inputs, append_volume_regions, get_bed_excluded_regions_at};

const EPSILON: f64 = 1.0e-4;

/// `is_valid_bed_exclude_volumes_string` (`PrintConfig.cpp:14298-14317`).
pub fn is_valid_bed_exclude_volumes_string(value: &str, printable_height: f64) -> bool {
    if value.is_empty() {
        return true;
    }
    let mut found_nonempty = false;
    for spec in value
        .split(['|', '\n'])
        .map(str::trim)
        .filter(|spec| !spec.is_empty())
    {
        found_nonempty = true;
        let mut parsed = Vec::new();
        append_volume_regions(
            &mut parsed,
            spec,
            printable_height.max(0.0),
            CoordinateScale::Normal,
        );
        if parsed.len() != 1 {
            return false;
        }
    }
    found_nonempty
}

/// `has_bed_exclude_volumes(const DynamicPrintConfig&)` (`PrintConfig.cpp:14346-14355`).
pub fn has_bed_exclude_volumes(config: &DynamicPrintConfig) -> bool {
    Inputs::read(config, CoordinateScale::Normal).collision_volumes_configured()
}

/// `active_bed_exclude_volume_mode(const DynamicPrintConfig&)` (`PrintConfig.cpp:14364-14369`).
pub fn active_bed_exclude_volume_mode(config: &DynamicPrintConfig) -> BedExcludeVolumeMode {
    let inputs = Inputs::read(config, CoordinateScale::Normal);
    if inputs.collision_volumes_configured() {
        inputs.mode
    } else {
        BedExcludeVolumeMode::Shared
    }
}

/// `get_bed_excluded_area(const PrintConfig&)` (`PrintConfig.cpp:14347-14363`).
pub(crate) fn get_bed_excluded_area_at(
    config: &DynamicPrintConfig,
    scale: CoordinateScale,
) -> Vec<Polygon> {
    get_bed_excluded_regions_at(config, scale)
        .into_iter()
        .filter(|region| (!region.has_z_range || region.z_min <= EPSILON) && region.z_max > EPSILON)
        .map(|region| region.polygon)
        .collect()
}

/// `is_bed_exclusion_volume_syntax` (`PrintConfig.cpp:13926-13929`).
pub fn is_bed_exclusion_volume_syntax(value: &str) -> bool {
    value.contains('|') || (value.contains("..") && value.contains(';'))
}

/// `append_bed_exclude_volumes` (`PrintConfig.cpp:14358-14383`).
pub fn append_bed_exclude_volumes(config: &mut DynamicPrintConfig, definition: &str) {
    if definition.is_empty() {
        return;
    }
    let append = |current: &str| {
        if current.is_empty() {
            definition.to_owned()
        } else {
            format!("{current}|{definition}")
        }
    };
    let per_extruder = matches!(
        config.option("bed_exclude_volume_mode"),
        crate::project_slice::gcode_emit::wipe_tower_estimate::config::ConfigValue::Enum(ref mode)
            if mode == "per_extruder"
    );
    if per_extruder {
        let mut definitions = match config.option("extruder_bed_exclude_volumes") {
            crate::project_slice::gcode_emit::wipe_tower_estimate::config::ConfigValue::Strings(
                values,
            ) => values,
            _ => Vec::new(),
        };
        let extruder_count = match config.option("nozzle_diameter") {
            crate::project_slice::gcode_emit::wipe_tower_estimate::config::ConfigValue::Floats(
                values,
            ) => values.len(),
            _ => 0,
        }
        .max(1);
        definitions.resize(definitions.len().max(extruder_count), String::new());
        for definition in definitions.iter_mut().take(extruder_count) {
            *definition = append(definition);
        }
        let json = serde_json::to_string(&definitions).expect("strings JSON");
        if let Ok(token) = encode_config_value_by_key("extruder_bed_exclude_volumes", &json) {
            let _ = config.set_deserialize_strict("extruder_bed_exclude_volumes", &token);
        }
        return;
    }
    let current = match config.option("bed_exclude_volumes") {
        crate::project_slice::gcode_emit::wipe_tower_estimate::config::ConfigValue::Text(value) => {
            value
        }
        _ => String::new(),
    };
    let json = serde_json::to_string(&append(&current)).expect("string JSON");
    if let Ok(token) = encode_config_value_by_key("bed_exclude_volumes", &json) {
        let _ = config.set_deserialize_strict("bed_exclude_volumes", &token);
    }
}
