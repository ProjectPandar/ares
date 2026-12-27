//! Applied `full_print_config()` source for placeholder variables
//! (`PrintBase.hpp:393`, `PlaceholderParser.cpp:995-1001`).

use std::collections::HashSet;

use crate::options::registry::{self};
use crate::options::{LegacyAction, collect_config_entries, find_explicit_rule};
use crate::project::raw_settings::ProjectSettingsRaw;
use crate::{ProjectSettings, SliceError};

use super::super::value::{Config, Value};
use super::parse::parse_value;

pub(in crate::project_slice::gcode_emit) fn insert_full_print_config(
    config: &mut Config,
    settings: &ProjectSettings,
    raw: &ProjectSettingsRaw,
) -> Result<(), SliceError> {
    let entries = collect_config_entries(settings)
        .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
    let mut inserted = HashSet::with_capacity(entries.len() + 64);
    for entry in entries {
        let Some(definition) = registry::option_definition(&entry.key) else {
            continue;
        };
        if !definition.full_config_default && !raw.contains_key(&entry.key) {
            continue;
        }
        if is_private_print_host_field(&entry.key) {
            continue;
        }
        config.insert(
            entry.key.clone(),
            parse_value(&entry.token, Some(definition.kind), &entry.key),
        );
        inserted.insert(entry.key);
    }
    for (key, value) in raw.entries() {
        if inserted.contains(key)
            || matches!(key.as_str(), "from" | "name" | "version" | "extruder")
        {
            continue;
        }
        if find_explicit_rule(key).is_some_and(|rule| {
            !matches!(rule.action, LegacyAction::DeferredProfileBookkeeping { .. })
        }) {
            continue;
        }
        let Some(definition) = registry::option_definition(key) else {
            continue;
        };
        if is_private_print_host_field(key) {
            continue;
        }
        let Some(token) = value
            .option_token(key)
            .map_err(|error| SliceError::InvalidInput(error))?
        else {
            continue;
        };
        config.insert(key.clone(), parse_value(&token, Some(definition.kind), key));
        inserted.insert(key.clone());
    }
    for definition in registry::option_definitions() {
        if !definition.full_config_default
            || definition.default_is_nil
            || inserted.contains(definition.key)
            || is_private_print_host_field(definition.key)
        {
            continue;
        }
        let value = parse_value(
            definition.default_wire_value,
            Some(definition.kind),
            definition.key,
        );
        config.insert(definition.key, value);
        inserted.insert(definition.key.to_owned());
    }
    // Native's full_print_config keeps the registered default slot map (1 per
    // filament) while print.config() carries the derived 0-based indices.
    let filament_count = settings.project.gcode.filament_map.0.len();
    if filament_count > 0 {
        config.insert(
            "filament_map_2",
            Value::List(vec![Value::Integer(1); filament_count]),
        );
    }
    Ok(())
}

fn is_private_print_host_field(key: &str) -> bool {
    crate::project::export::is_private_print_host_field(key)
}
