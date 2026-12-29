//! `Tab::validate_filament_temperature_pairs` (`Tab.cpp:8870-8962`): first-layer and
//! other-layer nozzle / bed temperature pairs of a dirty filament preset.

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

use super::{
    config::scalar,
    loaded::loaded_catalog,
    preset_editor::{draft, spec},
};
use crate::{ConfigOverrides, SliceError, project::raw_settings::RawConfigValue};

const BED_RULES: [(&str, &str, &str, i32); 6] = [
    (
        "Smooth Cool Plate",
        "cool_plate_temp_initial_layer",
        "cool_plate_temp",
        15,
    ),
    (
        "Engineering Plate",
        "eng_plate_temp_initial_layer",
        "eng_plate_temp",
        15,
    ),
    (
        "Smooth High Temp Plate",
        "hot_plate_temp_initial_layer",
        "hot_plate_temp",
        15,
    ),
    (
        "Textured PEI Plate",
        "textured_plate_temp_initial_layer",
        "textured_plate_temp",
        15,
    ),
    (
        "Textured Cool Plate",
        "textured_cool_plate_temp_initial_layer",
        "textured_cool_plate_temp",
        15,
    ),
    (
        "Cool Plate (SuperTack)",
        "supertack_plate_temp_initial_layer",
        "supertack_plate_temp",
        15,
    ),
];

fn suppressed() -> &'static Mutex<HashSet<String>> {
    static SET: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    SET.get_or_init(|| Mutex::new(HashSet::new()))
}

/// The session opt-out checkbox: no preset data or file is changed.
pub fn suppress_filament_temperature_warning(name: &str) {
    if !name.is_empty() {
        suppressed()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(name.to_owned());
    }
}

fn first_int(config: &super::PresetConfig, key: &str) -> Option<i32> {
    match config.0.get(key)? {
        RawConfigValue::List(values) => values
            .first()
            .and_then(|value| scalar(value).ok())
            .and_then(|text| text.parse().ok()),
        value => scalar(value).ok()?.parse().ok(),
    }
}

/// Warning text for a dirty filament preset (`None` when clean, suppressed or
/// within limits). The caller shows Continue / Back and the session checkbox.
pub fn preset_temperature_warning(
    catalog_json: &str,
    name: &str,
    overrides: &ConfigOverrides,
) -> Result<Option<String>, SliceError> {
    let spec = spec("filament")?;
    let loaded = loaded_catalog(catalog_json)?;
    let original = super::preset_editor::config_for(&loaded, &spec, name)?;
    let (edited, _) = draft(&spec, &original, overrides, None)?;
    if edited.dirty_options_deep(&original, true)?.is_empty() {
        return Ok(None);
    }
    if suppressed()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .contains(name)
    {
        return Ok(None);
    }
    let mut rules: Vec<(&str, &str, &str, i32)> = vec![(
        "Nozzle",
        "nozzle_temperature_initial_layer",
        "nozzle_temperature",
        30,
    )];
    rules.extend(BED_RULES);
    let mut invalid = String::new();
    let mut count = 0;
    for (label, first_key, other_key, max_delta) in rules {
        let (Some(first), Some(other)) =
            (first_int(&edited, first_key), first_int(&edited, other_key))
        else {
            continue;
        };
        if first <= 0 || other <= 0 {
            continue;
        }
        let delta = (first - other).abs();
        if delta <= max_delta {
            continue;
        }
        invalid.push_str(&format!(
            " - {label}:\n    \u{2022} first layer {first} \u{2103}, other layers {other} \u{2103}\n    \u{2022} max delta {max_delta} \u{2103}, current delta {delta} \u{2103}\n"
        ));
        count += 1;
    }
    if count == 0 {
        return Ok(None);
    }
    Ok(Some(format!(
        "Some first-layer and other-layer temperature pairs exceed safety limits.\n\nInvalid pairs:\n{invalid}\nYou can go back to edit values, or continue if this is intentional.\n\nContinue anyway?"
    )))
}
