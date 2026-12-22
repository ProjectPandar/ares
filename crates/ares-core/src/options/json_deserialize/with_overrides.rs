use std::collections::BTreeMap;

use serde::de::value::{BorrowedStrDeserializer, MapDeserializer};

use super::decode_preset_values;
use crate::{
    ConfigOverrides,
    options::{ProjectSettingsBuilder, project_deserialize, registry::option_definition},
    project::raw_settings::{RawConfigValue, RawValueRef},
};

pub(crate) fn deserialize_config_values_with_overrides(
    input: RawConfigValue,
    overrides: &ConfigOverrides,
) -> Result<ProjectSettingsBuilder, String> {
    let values = decode_preset_values(input, false).map_err(|error| error.to_string())?;
    project_deserialize::deserialize_config_map_with_overrides(
        RawConfigValue::Object(values),
        overrides,
    )
}

pub(crate) fn deserialize_config_values_ref_with_overrides(
    values: &BTreeMap<String, RawConfigValue>,
    overrides: &ConfigOverrides,
) -> Result<ProjectSettingsBuilder, String> {
    let mut entries = Vec::with_capacity(values.len());
    for (key, value) in values {
        let entry = match option_definition(key) {
            Some(definition) => super::decode_borrowed_value(key, definition.kind, value)?,
            None => RawValueRef::Borrowed(value),
        };
        entries.push((BorrowedStrDeserializer::new(key.as_str()), entry));
    }
    project_deserialize::deserialize_config_map_with_overrides(
        MapDeserializer::new(entries.into_iter()),
        overrides,
    )
}

pub(crate) fn deserialize_refreshed_config_with_overrides(
    input: RawConfigValue,
    overrides: &ConfigOverrides,
) -> Result<ProjectSettingsBuilder, String> {
    let values = decode_preset_values(input, false).map_err(|error| error.to_string())?;
    deserialize_project_builder_with_overrides(RawConfigValue::Object(values), overrides)
}

pub(crate) fn deserialize_project_builder_with_overrides(
    input: RawConfigValue,
    overrides: &ConfigOverrides,
) -> Result<ProjectSettingsBuilder, String> {
    // `Config.cpp:1151-1154`: authored project-file thumbnails are converted
    // by `normalize_loaded_composites` at the archive/project load boundary;
    // this typed application only copies values, so thumbnails filled from
    // preset/default fields keep their registered spelling.
    project_deserialize::deserialize_config_map_with_overrides(input, overrides)
}

pub(crate) fn deserialize_preset_project_builder_with_overrides(
    input: RawConfigValue,
    overrides: &ConfigOverrides,
) -> Result<ProjectSettingsBuilder, String> {
    let values = decode_preset_values(input, true).map_err(|error| error.to_string())?;
    project_deserialize::deserialize_project_builder_with_overrides(
        RawConfigValue::Object(values),
        overrides,
    )
}
