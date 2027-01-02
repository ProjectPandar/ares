//! Preset edits returned by calibration preparation: the browser places them
//! into the process, filament and printer drafts, and requests send them back
//! as named preset edits.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{ConfigOverrides, PresetEdit, ProfileKind, SliceError};

/// Serialized option tokens of one edited preset (`OptionValue` wire shape).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CalibrationPresetEdit {
    pub name: String,
    pub values: BTreeMap<String, serde_json::Value>,
}

/// The edits of the three presets calibration preparation changes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CalibrationPresetEdits {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub printer: Option<CalibrationPresetEdit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub process: Option<CalibrationPresetEdit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filament: Option<CalibrationPresetEdit>,
}

pub(crate) fn object_token<T: Serialize>(key: &str, value: &T) -> Result<String, SliceError> {
    let typed = serde_json::to_string(value)
        .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
    crate::options::encode_config_value_by_key(key, &typed).map_err(SliceError::InvalidInput)
}

pub(crate) fn scalar_token<T: Serialize>(
    key: &str,
    value: &T,
) -> Result<serde_json::Value, SliceError> {
    object_token(key, value).map(serde_json::Value::String)
}

pub(crate) fn vector_tokens<T: Serialize>(
    key: &str,
    values: &[T],
) -> Result<serde_json::Value, SliceError> {
    let typed = serde_json::to_string(values)
        .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
    let serialized = crate::options::encode_config_value_by_key(key, &typed)
        .map_err(SliceError::InvalidInput)?;
    Ok(serde_json::Value::Array(
        serialized
            .split(',')
            .map(|token| serde_json::Value::String(token.to_owned()))
            .collect(),
    ))
}

impl CalibrationPresetEdit {
    fn new(name: String) -> Self {
        Self {
            name,
            values: BTreeMap::new(),
        }
    }

    fn insert(&mut self, key: &str, value: serde_json::Value) {
        self.values.insert(key.to_owned(), value);
    }

    fn into_overrides(self) -> Result<ConfigOverrides, SliceError> {
        let map: serde_json::Map<String, serde_json::Value> = self.values.into_iter().collect();
        let json = serde_json::to_vec(&serde_json::Value::Object(map))
            .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
        ConfigOverrides::from_json(&json)
    }
}

impl CalibrationPresetEdits {
    fn edit(slot: &mut Option<CalibrationPresetEdit>, name: String) -> &mut CalibrationPresetEdit {
        slot.get_or_insert_with(|| CalibrationPresetEdit::new(name))
    }

    pub(crate) fn printer_scalar(
        &mut self,
        project: &crate::Project,
        key: &str,
        value: serde_json::Value,
    ) {
        Self::edit(&mut self.printer, project.calibration_printer_name()).insert(key, value);
    }

    pub(crate) fn process_scalar(
        &mut self,
        project: &crate::Project,
        key: &str,
        value: serde_json::Value,
    ) {
        Self::edit(&mut self.process, project.calibration_process_name()).insert(key, value);
    }

    pub(crate) fn filament_scalar(
        &mut self,
        project: &crate::Project,
        key: &str,
        value: serde_json::Value,
    ) {
        Self::edit(&mut self.filament, project.calibration_filament_name()).insert(key, value);
    }

    pub(crate) fn merge(&mut self, other: Self) {
        for (slot, incoming) in [
            (&mut self.printer, other.printer),
            (&mut self.process, other.process),
            (&mut self.filament, other.filament),
        ] {
            if let Some(incoming) = incoming {
                let target = slot.get_or_insert_with(|| CalibrationPresetEdit::new(incoming.name));
                target.values.extend(incoming.values);
            }
        }
    }

    /// The request overrides carrying these edits as named preset drafts.
    pub fn with_overrides(&self, base: ConfigOverrides) -> Result<ConfigOverrides, SliceError> {
        let mut edits = base.preset_edits().to_vec();
        for (kind, edit) in [
            (ProfileKind::Machine, self.printer.as_ref()),
            (ProfileKind::Process, self.process.as_ref()),
            (ProfileKind::Filament, self.filament.as_ref()),
        ] {
            let Some(edit) = edit else {
                continue;
            };
            if edit.values.is_empty() {
                continue;
            }
            let overrides = CalibrationPresetEdit {
                name: edit.name.clone(),
                values: edit.values.clone(),
            }
            .into_overrides()?;
            edits.push(PresetEdit {
                kind,
                name: edit.name.clone(),
                overrides,
            });
        }
        Ok(base.with_preset_edits(edits))
    }
}
