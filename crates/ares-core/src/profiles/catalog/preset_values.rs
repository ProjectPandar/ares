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
    let value = match lookup(key) {
        Some(value) if option_definition(key).is_some() => value,
        _ => default_value(key)?.ok_or_else(|| invalid(format!("unknown option '{key}'")))?,
    };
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
    /// Normalized resolved configuration of the named presets, including
    /// hidden records, as one JSON object per name.
    pub fn preset_config_json(
        &self,
        kind: ProfileKind,
        names: &[String],
    ) -> Result<serde_json::Value, SliceError> {
        let catalog = self.catalog();
        let mut out = Vec::new();
        for name in names {
            let position = catalog
                .all_positions(kind)
                .into_iter()
                .find(|position| {
                    catalog.document(*position).name == *name
                        && catalog.missing_parent(*position).is_none()
                })
                .ok_or_else(|| invalid(format!("preset '{name}' was not found")))?;
            let mut raw = crate::profiles::project_refresh::preset::resolved_preset_config(
                catalog, kind, position,
            )?;
            raw.normalize_option_scalars()
                .map_err(SliceError::InvalidInput)?;
            normalize_preset_config(kind, &mut raw);
            out.push(
                serde_json::to_value(raw.as_map()).map_err(|error| invalid(error.to_string()))?,
            );
        }
        Ok(serde_json::Value::Array(out))
    }

    /// Normalized resolved configuration of the named presets as validated
    /// overrides, preserving raw list tokens instead of re-decoding them.
    pub fn preset_config_overrides(
        &self,
        kind: ProfileKind,
        names: &[String],
    ) -> Result<Vec<crate::ConfigOverrides>, SliceError> {
        let catalog = self.catalog();
        let mut out = Vec::new();
        for name in names {
            let position = catalog
                .all_positions(kind)
                .into_iter()
                .find(|position| {
                    catalog.document(*position).name == *name
                        && catalog.missing_parent(*position).is_none()
                })
                .ok_or_else(|| invalid(format!("preset '{name}' was not found")))?;
            let mut raw = crate::profiles::project_refresh::preset::resolved_preset_config(
                catalog, kind, position,
            )?;
            normalize_preset_config(kind, &mut raw);
            out.push(crate::ConfigOverrides::from_raw_map(raw.into_entries())?);
        }
        Ok(out)
    }
}

/// `Preset::normalize` (`Preset.cpp:533-577`): filament presets size their
/// per-filament vectors to the filament count and carry the identity key.
pub(in crate::profiles) fn normalize_preset_config(
    kind: ProfileKind,
    raw: &mut crate::project::raw_settings::ProjectSettingsRaw,
) {
    use crate::project::raw_settings::RawConfigValue;
    let identity = match kind {
        ProfileKind::Process => "print_settings_id",
        ProfileKind::Machine => "printer_settings_id",
        ProfileKind::Filament => "filament_settings_id",
    };
    let filament_count = if kind == ProfileKind::Filament {
        normalize_filament_vectors(raw)
    } else {
        1
    };
    let identity_value = RawConfigValue::List(vec![
        RawConfigValue::Text(String::new());
        if kind == ProfileKind::Filament {
            filament_count
        } else {
            1
        }
    ]);
    raw.insert(identity.to_owned(), identity_value);
}

fn is_filament_vector_key(key: &str) -> bool {
    use crate::OptionValueKind;
    if matches!(key, "compatible_prints" | "compatible_printers")
        || crate::filament_options_with_variant().contains(&key)
        || crate::profiles::project_refresh::filament_dev::dev_key(key)
    {
        return false;
    }
    let Some(definition) = crate::option_definition(key) else {
        return false;
    };
    !matches!(
        definition.kind,
        OptionValueKind::Float
            | OptionValueKind::FloatOrPercent
            | OptionValueKind::Percent
            | OptionValueKind::Int
            | OptionValueKind::Bool
            | OptionValueKind::Enum
            | OptionValueKind::String
            | OptionValueKind::Point
    )
}

fn resize_filament_vector(
    key: &str,
    items: &mut Vec<crate::project::raw_settings::RawConfigValue>,
    count: usize,
) {
    use crate::project::raw_settings::RawConfigValue;
    if items.len() == count {
        return;
    }
    if items.len() > count {
        items.truncate(count);
        return;
    }
    let fill = default_value(key)
        .ok()
        .flatten()
        .and_then(|value| match value {
            RawConfigValue::List(items) => items.first().cloned(),
            other => Some(other),
        })
        .or_else(|| items.first().cloned())
        .unwrap_or_else(|| RawConfigValue::Text(String::new()));
    items.resize(count, fill);
}

fn normalize_filament_vectors(raw: &mut crate::project::raw_settings::ProjectSettingsRaw) -> usize {
    use crate::project::raw_settings::RawConfigValue;
    let filament_count = match raw.get("filament_diameter") {
        Some(RawConfigValue::List(items)) => items.len().max(1),
        _ => 1,
    };
    let keys = raw
        .entries()
        .map(|(key, _)| key.clone())
        .collect::<Vec<_>>();
    for key in keys {
        if !is_filament_vector_key(&key) {
            continue;
        }
        let Some(RawConfigValue::List(items)) = raw.get_mut(&key) else {
            continue;
        };
        resize_filament_vector(&key, items, filament_count);
    }
    filament_count
}
