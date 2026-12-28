//! `PresetBundle.cpp:5799-5818` selector clamping for the GUI config.

use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};

pub(crate) const PHYSICAL_KEYS: [&str; 3] = [
    "support_filament",
    "support_interface_filament",
    "wipe_tower_filament",
];

pub(crate) const FEATURE_KEYS: [&str; 6] = [
    "outer_wall_filament_id",
    "inner_wall_filament_id",
    "sparse_infill_filament_id",
    "internal_solid_filament_id",
    "top_surface_filament_id",
    "bottom_surface_filament_id",
];

pub(crate) fn clamp_physical(value: i32, num_filaments: usize) -> i32 {
    let max = i32::try_from(num_filaments).unwrap_or(i32::MAX);
    value.clamp(0, max)
}

pub(crate) fn clamp_feature(value: i32, num_filaments: usize) -> i32 {
    let max = i32::try_from(num_filaments).unwrap_or(i32::MAX);
    if (0..=max).contains(&value) { value } else { 0 }
}

pub(crate) fn clamp_raw_filament_selectors(raw: &mut ProjectSettingsRaw, num_filaments: usize) {
    for key in PHYSICAL_KEYS {
        let Some(value) = raw
            .get(key)
            .and_then(RawConfigValue::token)
            .and_then(|token| token.trim().parse::<i32>().ok())
        else {
            continue;
        };
        let clamped = clamp_physical(value, num_filaments);
        if clamped != value {
            raw.insert(key.to_owned(), RawConfigValue::Text(clamped.to_string()));
        }
    }
    for key in FEATURE_KEYS {
        let Some(value) = raw
            .get(key)
            .and_then(RawConfigValue::token)
            .and_then(|token| token.trim().parse::<i32>().ok())
        else {
            continue;
        };
        let clamped = clamp_feature(value, num_filaments);
        if clamped != value {
            raw.insert(key.to_owned(), RawConfigValue::Text(clamped.to_string()));
        }
    }
}
