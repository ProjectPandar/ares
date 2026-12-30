//! `PublishSettings.cpp:22-628`: published-3MF key sets, variant columns,
//! payload filtering/masking and extruder-layout mapping.

mod filter;
mod keys;
mod layout;
mod overlay;
mod overlay_growth;
mod overlay_materials;
mod overlay_place;
mod overlay_slot;
mod variant;

pub use filter::filter_published_config;
pub use keys::{
    PublishablePrinterOption, collect_dirty_settings_keys, normalize_filament_type,
    publish_base_key, publish_key_index, publish_material_base_name, publish_mixed_keys,
    publish_structural_keys, publishable_printer_keys, publishable_printer_retraction_options,
    publishable_printer_z_hop_options,
};
pub use overlay::{PublishedOverlayInput, PublishedOverlayOutput, apply_published_overlay};
pub use variant::PublishResolvedColumn;

use std::collections::BTreeMap;

use crate::ConfigOverrides;
use crate::project::raw_settings::RawConfigValue;

pub(crate) type ConfigMap = BTreeMap<String, RawConfigValue>;

pub(crate) fn raw_map(overrides: &ConfigOverrides) -> ConfigMap {
    overrides.raw_map()
}

pub(crate) fn overrides_from_raw(map: ConfigMap) -> Result<ConfigOverrides, crate::SliceError> {
    ConfigOverrides::from_raw_map(map)
}

pub(crate) fn raw_tokens(value: Option<&RawConfigValue>) -> Vec<String> {
    let Some(value) = value else {
        return Vec::new();
    };
    match value {
        RawConfigValue::List(items) => items.iter().filter_map(token).collect(),
        other => token(other).into_iter().collect(),
    }
}

pub(crate) fn token(value: &RawConfigValue) -> Option<String> {
    match value {
        RawConfigValue::Text(text) => Some(text.clone()),
        RawConfigValue::Number(number) => Some(number.to_string()),
        RawConfigValue::Flag(flag) => Some(u8::from(*flag).to_string()),
        RawConfigValue::Null => Some("nil".to_owned()),
        RawConfigValue::List(_) | RawConfigValue::Object(_) => None,
    }
}

pub(crate) fn strings(map: &ConfigMap, key: &str) -> Vec<String> {
    raw_tokens(map.get(key))
}

pub(crate) fn integers(map: &ConfigMap, key: &str) -> Vec<i64> {
    strings(map, key)
        .into_iter()
        .filter_map(|token| token.parse::<i64>().ok())
        .collect()
}

pub(crate) fn booleans(map: &ConfigMap, key: &str) -> Vec<bool> {
    strings(map, key)
        .into_iter()
        .map(|token| matches!(token.as_str(), "1" | "true" | "True"))
        .collect()
}

pub(crate) fn first_string(map: &ConfigMap, key: &str) -> String {
    strings(map, key).into_iter().next().unwrap_or_default()
}

pub(crate) fn set_strings(map: &mut ConfigMap, key: &str, values: Vec<String>) {
    map.insert(
        key.to_owned(),
        RawConfigValue::List(values.into_iter().map(RawConfigValue::Text).collect()),
    );
}

pub(crate) fn set_integers(map: &mut ConfigMap, key: &str, values: Vec<i64>) {
    set_strings(
        map,
        key,
        values.into_iter().map(|value| value.to_string()).collect(),
    );
}

pub(crate) fn set_booleans(map: &mut ConfigMap, key: &str, values: Vec<bool>) {
    set_strings(
        map,
        key,
        values
            .into_iter()
            .map(|value| u8::from(value).to_string())
            .collect(),
    );
}

pub fn publish_filament_columns(self_index: &[i64], slot: usize) -> Vec<usize> {
    variant::publish_filament_columns(self_index, slot)
}

pub fn publish_filament_columns_config(config: &ConfigOverrides, slot: usize) -> Vec<usize> {
    variant::columns_from_config_raw(&config.raw_map(), slot)
}

pub fn publish_filament_local_to_file(
    config: &ConfigOverrides,
    slot: usize,
    local: usize,
) -> Option<usize> {
    variant::local_to_file_raw(&config.raw_map(), slot, local)
}

pub fn publish_match_variant(
    config: &ConfigOverrides,
    slot: Option<usize>,
    name: &str,
) -> Option<usize> {
    variant::match_variant_raw(&config.raw_map(), slot, name)
}

pub fn publish_resolved_column(config: &ConfigOverrides, slot: usize) -> PublishResolvedColumn {
    variant::resolved_column_raw(&config.raw_map(), slot)
}

pub fn publish_normalize_material_entries(
    entries: &mut [crate::PublishedMaterialEntry],
    uncompacted: &ConfigOverrides,
    notices: &mut Vec<String>,
) {
    variant::normalize_material_entries_raw(entries, &uncompacted.raw_map(), notices);
}

pub fn resolve_published_extruder_slot(
    author: &crate::PublishedExtruderLayout,
    author_index: usize,
    receiver_printer: &ConfigOverrides,
    receiver_project: &ConfigOverrides,
) -> Option<usize> {
    layout::resolve_slot_raw(
        author,
        author_index,
        &receiver_printer.raw_map(),
        &receiver_project.raw_map(),
    )
}

pub struct PublishedSlotRequest<'a> {
    pub author: &'a crate::PublishedExtruderLayout,
    pub author_index: usize,
    pub receiver_printer: &'a ConfigOverrides,
    pub receiver_project: &'a ConfigOverrides,
    pub receiver_target: &'a ConfigOverrides,
    pub id_key: &'a str,
    pub variant_key: &'a str,
}

pub fn resolve_published_extruder_slot_with(request: &PublishedSlotRequest<'_>) -> Option<usize> {
    layout::resolve_slot_with_raw(
        request.author,
        request.author_index,
        &layout::SlotReceiver {
            printer: &request.receiver_printer.raw_map(),
            project: &request.receiver_project.raw_map(),
            target: &request.receiver_target.raw_map(),
        },
        &layout::SlotKeys {
            id: request.id_key,
            variant: request.variant_key,
        },
    )
}

pub fn make_publish_universal(config: &mut ConfigOverrides) {
    let mut map = config.raw_map();
    keys::make_publish_universal_raw(&mut map);
    if let Ok(updated) = ConfigOverrides::from_raw_map(map) {
        *config = updated;
    }
}
