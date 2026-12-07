use super::ProjectSettingsRaw;
use crate::{
    ConfigOverrides, ConfigSubstitution, ProjectSettings, SliceError,
    options::{json_deserialize, registry::OptionValueKind},
    project::raw_settings::RawConfigValue,
};

pub(super) fn saved_filament_limit(raw: &ProjectSettingsRaw) -> i32 {
    let count = match raw.get("filament_settings_id") {
        Some(RawConfigValue::List(ids)) => Some(ids.len()),
        Some(RawConfigValue::Text(wire)) => {
            match json_deserialize::decode(OptionValueKind::Strings, wire) {
                Ok(RawConfigValue::List(ids)) => Some(ids.len()),
                _ => None,
            }
        }
        _ => None,
    };
    count
        .and_then(|count| i32::try_from(count).ok())
        .unwrap_or(i32::MAX)
}

pub(super) fn normalize_embedded(
    raw: &mut ProjectSettingsRaw,
    substitutions: &mut Vec<ConfigSubstitution>,
) {
    // Config.cpp:905-990 ignores non-string/non-array values. Legacy rewriting
    // precedes `set_deserialize_raw` substitutions (Config.cpp:596-617,654-676).
    let record_infill_first = matches!(raw.get("wall_infill_order"), Some(RawConfigValue::Text(order))
        if crate::options::legacy::handle_legacy_derived("wall_infill_order", order).is_some())
        && raw.entries().any(|(key, value)| {
            key.eq_ignore_ascii_case("name")
                && matches!(value, RawConfigValue::Text(name) if name == "project_settings")
        });
    raw.drop_invalid_wire_scalars();
    raw.handle_legacy();
    substitutions.extend(raw.normalize_embedded_wire_substitutions());
    substitutions.sort_by(|left, right| left.key.cmp(&right.key));
    if record_infill_first {
        record_legacy_infill_order(raw);
    }
}

// ConfigBase::load_from_json (Config.cpp:1077–1147) appends to the bound
// process column before the CLI decides whether to refresh unlisted settings.
fn record_legacy_infill_order(raw: &mut ProjectSettingsRaw) {
    const CHANGES: &str = "different_settings_to_system";
    const INFILL_FIRST: &str = "is_infill_first";
    let Some(mut columns) = embedded_strings(raw.get(CHANGES)) else {
        return;
    };
    if columns.is_empty() {
        let filament_count =
            embedded_strings(raw.get("filament_settings_id")).map_or(0, |ids| ids.len());
        columns.resize(filament_count + 2, String::new());
    }
    let process = &mut columns[0];
    if crate::options::unescape_strings_cstyle(process)
        .is_ok_and(|keys| keys.iter().any(|key| key == INFILL_FIRST))
    {
        return;
    }
    if !process.is_empty() {
        process.push(';');
    }
    process.push_str(INFILL_FIRST);
    raw.insert_strings(CHANGES, &columns);
}

fn embedded_strings(value: Option<&RawConfigValue>) -> Option<Vec<String>> {
    match value {
        Some(RawConfigValue::Text(wire)) => crate::options::unescape_strings_cstyle(wire).ok(),
        Some(RawConfigValue::List(values)) => values
            .iter()
            .map(|value| match value {
                RawConfigValue::Text(text) => Some(text.clone()),
                _ => None,
            })
            .collect(),
        None => Some(Vec::new()),
        _ => None,
    }
}

pub(super) fn resolve(
    mut project_settings_raw: ProjectSettingsRaw,
    overrides: &ConfigOverrides,
    materialize_retained_defaults: bool,
) -> Result<(ProjectSettingsRaw, ProjectSettings), SliceError> {
    // Preset.cpp:1059-1089 constructs retained presets over their full defaults,
    // excluding embedded connection credentials from the project overlay.
    if materialize_retained_defaults {
        crate::profiles::apply_retained_preset_defaults(&mut project_settings_raw, None)?;
    }
    // Overrides win over document values (`apply_only`, `Config.cpp:461`).
    overrides.apply(&mut project_settings_raw)?;
    // Same upstream deserializer semantics as preset documents: JSON
    // strings on vector-kind options deserialize through
    // `ConfigOptionVector::deserialize` (`Config.hpp:868-887`,
    // `ConfigOptionStrings::deserialize`, `Config.hpp:1153-1159`) — a bare
    // scalar is a single-element vector, an empty string an empty one.
    project_settings_raw
        .normalize_wire_vector_shapes()
        .map_err(|error| {
            SliceError::InvalidInput(format!("invalid project settings JSON: {error}"))
        })?;
    // Caller overrides are a later serialized write (`Config.cpp:602`);
    // normalize their tokens without repeating an embedded-only load pass.
    if !overrides.is_empty() {
        project_settings_raw.handle_legacy_after_merge(overrides);
    }
    // The array branch of the same upstream load: joined string arrays bind
    // scalar options (`Config.cpp:945-1001`), so the validation flat map and
    // the typed builders see the bound scalar, not the array.
    project_settings_raw
        .normalize_scalar_arrays()
        .map_err(|error| {
            SliceError::InvalidInput(format!("invalid project settings JSON: {error}"))
        })?;
    let mut materialized_settings_raw = project_settings_raw.clone();
    materialized_settings_raw.complete_filament_variant_defaults()?;
    let settings = <crate::options::ProjectSettingsBuilder as serde::Deserialize>::deserialize(
        materialized_settings_raw.into_object(),
    )
    .map_err(|error| SliceError::InvalidInput(format!("invalid project settings JSON: {error}")))?
    .resolve();

    Ok((project_settings_raw, settings))
}
