use crate::OptionValueKind as Kind;
use crate::options::{format_number, json_deserialize};
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};

use super::{
    FEATURE_FILAMENT_KEYS, SPIRAL_ALTERNATE_EXTRA_WALL, SPIRAL_RETRACT,
    SPIRAL_SPARSE_INFILL_DENSITY, SPIRAL_TOP_SHELL_LAYERS, SPIRAL_WALL_LOOPS,
    legacy_extruder_assignments, normalized_resolution,
};

// PrintConfig.cpp:97–121 and :8796–8810.
pub(crate) const FILAMENT_OVERRIDE_KEYS: [&str; 19] = [
    "filament_retraction_length",
    "filament_z_hop",
    "filament_z_hop_types",
    "filament_retract_lift_above",
    "filament_retract_lift_below",
    "filament_retract_lift_enforce",
    "filament_retraction_speed",
    "filament_deretraction_speed",
    "filament_retract_restart_extra",
    "filament_retraction_minimum_travel",
    "filament_retract_length_toolchange",
    "filament_retract_restart_extra_toolchange",
    "filament_wipe_distance",
    "filament_retract_when_changing_layer",
    "filament_wipe",
    "filament_retract_before_wipe",
    "filament_retract_after_wipe",
    "filament_long_retractions_when_cut",
    "filament_retraction_distances_when_cut",
];

pub(crate) fn raw_legacy_extruder(raw: &ProjectSettingsRaw) -> Option<i32> {
    integer(raw, "extruder")
}

fn integer(raw: &ProjectSettingsRaw, key: &str) -> Option<i32> {
    let token = raw.get(key)?.token()?;
    json_deserialize::scalar_token(Kind::Int, &token)
        .ok()?
        .parse()
        .ok()
}

fn token_is(raw: &ProjectSettingsRaw, key: &str, token: &str) -> bool {
    raw.get(key).and_then(RawConfigValue::token).as_deref() == Some(token)
}

// DynamicPrintConfig::normalize_fdm (PrintConfig.cpp:10348–10422).
pub(crate) fn normalize_fdm(raw: &mut ProjectSettingsRaw, used_filaments: usize) {
    let extruder = raw_legacy_extruder(raw);
    raw.remove("extruder");
    let selectors = FEATURE_FILAMENT_KEYS.map(|key| integer(raw, key));
    for (key, assignment) in FEATURE_FILAMENT_KEYS
        .into_iter()
        .zip(legacy_extruder_assignments(extruder, selectors))
    {
        if let Some(id) = assignment {
            raw.insert(key.to_owned(), RawConfigValue::Text(id.to_string()));
        }
    }

    if token_is(raw, "spiral_mode", "1") {
        for key in [
            "retract_when_changing_layer",
            "filament_retract_when_changing_layer",
        ] {
            let count = raw.get(key).map_or(0, RawConfigValue::len);
            raw.insert(
                key.to_owned(),
                RawConfigValue::List(vec![RawConfigValue::Flag(SPIRAL_RETRACT); count]),
            );
        }
        for (key, value) in [
            (
                "wall_loops",
                RawConfigValue::Text(SPIRAL_WALL_LOOPS.to_string()),
            ),
            (
                "alternate_extra_wall",
                RawConfigValue::Flag(SPIRAL_ALTERNATE_EXTRA_WALL),
            ),
            (
                "top_shell_layers",
                RawConfigValue::Text(SPIRAL_TOP_SHELL_LAYERS.to_string()),
            ),
            (
                "sparse_infill_density",
                RawConfigValue::Text(format!("{SPIRAL_SPARSE_INFILL_DENSITY}%")),
            ),
        ] {
            raw.insert(key.to_owned(), value);
        }
    }

    let resolution = raw
        .get("resolution")
        .and_then(RawConfigValue::token)
        .and_then(|token| {
            json_deserialize::scalar_token(Kind::Float, &token)
                .ok()?
                .parse::<f64>()
                .ok()
        });
    if let Some(resolution) = resolution {
        let normalized = normalized_resolution(resolution);
        if normalized != resolution {
            raw.insert(
                "resolution".to_owned(),
                RawConfigValue::Text(format_number(normalized)),
            );
        }
    }

    if used_filaments > 0 && raw.contains_key("enable_prime_tower") {
        let smooth = token_is(raw, "timelapse_type", "1");
        let by_object = token_is(raw, "print_sequence", "by object");
        if !smooth && (used_filaments == 1 || by_object) {
            raw.insert("enable_prime_tower".to_owned(), RawConfigValue::Flag(false));
        }
        let support_layer_height = "independent_support_layer_height";
        if token_is(raw, "enable_prime_tower", "1") {
            raw.insert(support_layer_height.to_owned(), RawConfigValue::Flag(false));
        } else if !raw.contains_key(support_layer_height) {
            raw.insert(support_layer_height.to_owned(), RawConfigValue::Flag(true));
        }
    }
}
