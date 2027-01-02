//! Resolved preset option values (`Preset::config` after loading).

use std::collections::BTreeMap;

use super::{Catalog, invalid, resolved_fields};
use crate::SliceError;
use crate::options::registry::option_definition;
use crate::profiles::{ProfileKind, project_refresh::keys::default_value};
use crate::project::raw_settings::RawConfigValue;

impl Catalog {
    /// `keys` of the preset at `position` as upstream holds them after load:
    /// the parent's config with the preset's own values applied
    /// (`PresetBundle.cpp:4885-4927`, `config = *default_config;
    /// config.apply(config_src)`), down the whole `inherits` chain. A root
    /// preset starts from the default preset (`:4919-4924`), so a key no
    /// chain member sets has the default preset's value. The chain is
    /// resolved here rather than stored, so the
    /// `extend_default_config_length` vector padding (`:4928`) is not
    /// applied. An inherited user preset uses the merged variant layout
    /// (`Preset.cpp:1907-1914`).
    pub(in crate::profiles) fn resolved_values(
        &self,
        position: usize,
        keys: &[&str],
    ) -> Result<BTreeMap<String, RawConfigValue>, SliceError> {
        if self.is_user_scope(position) && self.leaf_inherits(position).is_some() {
            let raw = resolved_fields(self, position, self.records[position].kind)?;
            return keys
                .iter()
                .map(|key| resolve_key(key, |key| raw.get(key).cloned()))
                .collect();
        }
        let layers = self.resolved_layers(position)?;
        keys.iter()
            .map(|key| {
                resolve_key(key, |key| {
                    layers
                        .iter()
                        .rev()
                        .find_map(|layer| layer.fields.get(key))
                        .cloned()
                })
            })
            .collect()
    }
}

fn resolve_key(
    key: &str,
    lookup: impl FnOnce(&str) -> Option<RawConfigValue>,
) -> Result<(String, RawConfigValue), SliceError> {
    let mut value = match lookup(key) {
        Some(value) if option_definition(key).is_some() => value,
        _ => default_value(key)?.ok_or_else(|| invalid(format!("unknown option '{key}'")))?,
    };
    if matches!(value, RawConfigValue::List(_)) {
        crate::options::json_deserialize::normalize_authored_preset_vector(key, &mut value)
            .map_err(SliceError::InvalidInput)?;
    }
    Ok((key.to_owned(), value))
}

/// `PresetCatalogHandle::preset_values` result: one resolved key map per
/// requested preset, serialized as a JSON array of objects whose values keep
/// the preset document shape (string or string array).
#[derive(Debug, serde::Serialize)]
#[serde(transparent)]
pub struct PresetValues(Vec<BTreeMap<String, RawConfigValue>>);

impl super::PresetCatalogHandle {
    /// The resolved `keys` of each named selectable preset of `kind`, in
    /// `names` order. A value is the resolved value of the key, else the
    /// default preset's.
    /// Rejects a name that is not selectable or misses a parent (upstream
    /// never loads such a preset, `Preset.cpp:1685-1691`) and an unknown key.
    pub fn preset_values(
        &self,
        kind: ProfileKind,
        names: &[String],
        keys: &[&str],
    ) -> Result<PresetValues, SliceError> {
        let catalog = self.catalog();
        names
            .iter()
            .map(|name| {
                let position = catalog
                    .selectable_position(kind, name)
                    .filter(|position| catalog.missing_parent(*position).is_none())
                    .ok_or_else(|| invalid(format!("preset '{name}' is not in the catalog")))?;
                catalog.resolved_values(position, keys)
            })
            .collect::<Result<_, _>>()
            .map(PresetValues)
    }
}

impl super::PresetCatalogHandle {
    /// Resolved `layer_height` of every process compatible with `printer`,
    /// including duplicates and presets outside machine limits (the VFA
    /// dialog filters those itself, `calib_dlg.cpp:957-973`).
    pub fn compatible_process_layer_heights(&self, printer: &str) -> Result<Vec<f64>, SliceError> {
        let filtered = self.filter_compatible(printer, None)?;
        let values = self.preset_values(
            ProfileKind::Process,
            filtered.process_names(),
            &["layer_height"],
        )?;
        let mut heights = Vec::new();
        for map in values.0 {
            let Some(raw) = map.get("layer_height") else {
                continue;
            };
            let token = raw
                .token()
                .ok_or_else(|| invalid("process layer_height has no value"))?;
            let value: f64 = token
                .parse()
                .map_err(|_| invalid(format!("invalid process layer_height '{token}'")))?;
            if value > 0.0 {
                heights.push(value);
            }
        }
        Ok(heights)
    }
}
