use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use super::super::project_refresh::{
    keys::full_config_value,
    preset::{connection, strings},
};
use super::typed::Typed;
use crate::{
    ProfileKind, SliceError,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(transparent)]
pub struct PresetConfig(pub(in crate::profiles) ProjectSettingsRaw);

impl PresetConfig {
    pub(in crate::profiles) fn defaults(kind: ProfileKind) -> Result<Self, SliceError> {
        let mut raw = ProjectSettingsRaw::default();
        raw.extend(super::super::project_refresh::default_preset_fields(kind)?);
        let mut config = Self(raw);
        config.set_string(super::collection::identity(kind), String::new());
        Ok(config)
    }

    // Preset::load_external_config (Preset.cpp:1091-1105): every key but the connection ones.
    pub(super) fn apply_project(&mut self, project: &ProjectSettingsRaw) -> Result<(), SliceError> {
        let keys = self
            .0
            .entries()
            .map(|(key, _)| key.clone())
            .collect::<Vec<_>>();
        for key in keys.into_iter().filter(|key| !connection(key)) {
            if let Some(value) = project_value(project, &key)? {
                self.0.insert(key, value.into_owned());
            }
        }
        Ok(())
    }

    pub(in crate::profiles) fn string(&self, key: &str) -> String {
        strings(&self.0, key).into_iter().next().unwrap_or_default()
    }

    pub(in crate::profiles) fn set_string(&mut self, key: &str, value: String) {
        let value = RawConfigValue::Text(value);
        let value = if crate::option_definition(key)
            .is_some_and(|definition| definition.kind == crate::OptionValueKind::Strings)
        {
            RawConfigValue::List(vec![value])
        } else {
            value
        };
        self.0.insert(key.to_owned(), value);
    }

    // Config.cpp:531-555: compare only common options, using their typed values.
    pub(super) fn diff(&self, other: &Self) -> Result<Vec<String>, SliceError> {
        let mut result = Vec::new();
        for (key, left) in self.0.entries() {
            let Some(right) = other.0.get(key) else {
                continue;
            };
            if !typed(key, left)?.same(&typed(key, right)?) {
                result.push(key.clone());
            }
        }
        Ok(result)
    }

    pub(super) fn whole_list(key: &str) -> bool {
        matches!(
            key,
            "printable_area"
                | "bed_exclude_area"
                | "compatible_prints"
                | "compatible_printers"
                | "thumbnails"
                | "wrapping_exclude_area"
        ) || crate::options::registry::option_edited_as_whole_list(key)
    }

    /// `Preset.cpp:4185-4270` (`deep_diff`) and `:4273-4288` (`dirty_options`).
    pub(super) fn dirty_options_deep(
        &self,
        edited: &Self,
        deep: bool,
    ) -> Result<Vec<String>, SliceError> {
        let mut result = if deep { Vec::new() } else { self.diff(edited)? };
        if deep {
            let keys: std::collections::BTreeSet<String> = self
                .0
                .entries()
                .map(|(key, _)| key.clone())
                .chain(edited.0.entries().map(|(key, _)| key.clone()))
                .collect();
            for key in keys {
                self.diff_key(edited, &key, &mut result)?;
            }
        }
        self.push_compatible_presence(edited, &mut result);
        Ok(result)
    }

    fn diff_key(
        &self,
        edited: &Self,
        key: &str,
        result: &mut Vec<String>,
    ) -> Result<(), SliceError> {
        match (edited.0.get(key), self.0.get(key)) {
            (Some(left), Some(right)) => self.push_changed(key, left, right, result),
            (Some(left), None) => {
                Self::push_present(key, left, result);
                Ok(())
            }
            (None, Some(right)) => {
                Self::push_present(key, right, result);
                Ok(())
            }
            (None, None) => Ok(()),
        }
    }

    fn push_compatible_presence(&self, edited: &Self, result: &mut Vec<String>) {
        for key in ["compatible_prints", "compatible_printers"] {
            if self.0.contains_key(key) != edited.0.contains_key(key) {
                result.push(key.to_owned());
            }
        }
    }

    fn push_changed(
        &self,
        key: &str,
        left: &RawConfigValue,
        right: &RawConfigValue,
        result: &mut Vec<String>,
    ) -> Result<(), SliceError> {
        let left = typed(key, left)?;
        let right = typed(key, right)?;
        if left.same(&right) || key == "default_filament_profile" {
            return Ok(());
        }
        if Self::whole_list(key) {
            result.push(key.to_owned());
            return Ok(());
        }
        if let Some(entries) = left.deep_diff(key, &right, true) {
            result.extend(entries);
        } else {
            result.push(key.to_owned());
        }
        Ok(())
    }

    fn push_present(key: &str, value: &RawConfigValue, result: &mut Vec<String>) {
        let is_vector = crate::option_definition(key).is_some_and(|definition| {
            crate::options::json_deserialize::is_vector(definition.kind) && !Self::whole_list(key)
        });
        if !is_vector {
            result.push(key.to_owned());
            return;
        }
        let len = match value {
            RawConfigValue::List(values) => values.len(),
            RawConfigValue::Text(text) => text.split([',', ';']).count(),
            _ => 1,
        };
        for index in 0..len {
            result.push(format!("{key}#{index}"));
        }
    }

    pub(super) fn same(&self, other: &Self) -> Result<bool, SliceError> {
        for (key, left) in self.0.entries() {
            if ignored(key) {
                continue;
            }
            if let Some(right) = other.0.get(key)
                && !typed(key, left)?.same(&typed(key, right)?)
            {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(super) fn dirty(&self, edited: &Self) -> Result<(bool, Vec<String>), SliceError> {
        let mut differences = self.diff(edited)?;
        for key in ["compatible_prints", "compatible_printers"] {
            if self.0.contains_key(key) != edited.0.contains_key(key)
                && !differences.iter().any(|entry| entry == key)
            {
                differences.push(key.to_owned());
            }
        }
        let dirty = differences.iter().any(|key| {
            !matches!(
                key.as_str(),
                "print_settings_id" | "filament_settings_id" | "printer_settings_id"
            )
        });
        Ok((dirty, differences))
    }
}

pub(super) fn typed(key: &str, raw: &RawConfigValue) -> Result<Typed, SliceError> {
    use crate::OptionValueKind as K;
    let definition =
        crate::option_definition(key).expect("preset collection keys have option definitions");
    // ConfigOption::serialize retains empty vectors and every nil slot; the
    // G-code export echo deliberately omits all-nil values and cannot be used here.
    let wire = match raw {
        RawConfigValue::Text(text) if definition.kind == K::String => {
            crate::options::escape_scalar_string(text)
        }
        RawConfigValue::List(values) if definition.kind == K::Strings => values
            .iter()
            .map(|value| {
                scalar(value)
                    .map(|value| crate::options::escape_string_vector_element(&value, values.len()))
            })
            .collect::<Result<Vec<_>, _>>()?
            .join(";"),
        RawConfigValue::List(values) if definition.kind == K::PointsGroups => values
            .iter()
            .map(|group| match group {
                RawConfigValue::List(points) => points
                    .iter()
                    .map(scalar)
                    .collect::<Result<Vec<_>, _>>()
                    .map(|points| points.join(",")),
                value => scalar(value),
            })
            .collect::<Result<Vec<_>, _>>()?
            // ConfigOptionPointsGroups::serialize (Config.hpp:1725-1735) joins groups with
            // '#', which deserialize splits on (:1748-1773).
            .join("#"),
        RawConfigValue::List(values) => values
            .iter()
            .map(scalar)
            .collect::<Result<Vec<_>, _>>()?
            .join(","),
        value => scalar(value)?,
    };
    Typed::parse(definition.kind, &wire)
        .map_err(|error| SliceError::InvalidInput(format!("{key}: {error}")))
}

pub(super) fn scalar(value: &RawConfigValue) -> Result<String, SliceError> {
    match value {
        RawConfigValue::Text(value) => Ok(value.clone()),
        RawConfigValue::Number(value) => Ok(value.to_string()),
        RawConfigValue::Flag(value) => Ok(u8::from(*value).to_string()),
        RawConfigValue::Null => Ok("nil".to_owned()),
        RawConfigValue::List(_) | RawConfigValue::Object(_) => Err(SliceError::InvalidInput(
            "invalid collection option shape".to_owned(),
        )),
    }
}

// Preset.cpp:3009-3024: complete profile_print_params_same exclusion set.
fn ignored(key: &str) -> bool {
    matches!(
        key,
        "compatible_prints"
            | "compatible_prints_condition"
            | "compatible_printers"
            | "compatible_printers_condition"
            | "inherits"
            | "print_settings_id"
            | "filament_settings_id"
            | "printer_settings_id"
            | "sla_print_settings_id"
            | "sla_material_settings_id"
            | "printer_model"
            | "printer_variant"
            | "default_print_profile"
            | "default_filament_profile"
            | "default_sla_print_profile"
            | "default_sla_material_profile"
    )
}

/// `key` of the project config the presets load from: the plater loads the 3MF over
/// `FullPrintConfig::defaults()` (Plater.cpp:9463), so an option the 3MF lacks holds its default.
pub(super) fn project_value<'a>(
    project: &'a ProjectSettingsRaw,
    key: &str,
) -> Result<Option<Cow<'a, RawConfigValue>>, SliceError> {
    Ok(match project.get(key) {
        Some(value) => Some(Cow::Borrowed(value)),
        None => full_config_value(key)?.map(Cow::Owned),
    })
}
