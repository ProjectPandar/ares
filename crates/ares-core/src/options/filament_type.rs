use serde::Serialize;
use serde_json::Value;

use crate::SliceError;

use super::SliceOptions;

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct FilamentTypeDisplay {
    pub value: String,
    pub displayed: String,
}

impl SliceOptions {
    pub fn filament_vendor(&self) -> Result<String, SliceError> {
        first_string_entry(self.values().get("filament_vendor"), "filament_vendor")
    }

    pub fn filament_type(&self) -> Result<String, SliceError> {
        first_string_entry(self.values().get("filament_type"), "filament_type")
    }

    pub fn filament_type_display(&self, id: usize) -> Result<FilamentTypeDisplay, SliceError> {
        let filament_type =
            optional_string_get_at(self.values().get("filament_type"), "filament_type", id)?
                .unwrap_or_else(|| "PLA".to_owned());
        let is_support = optional_bool_get_at(
            self.values().get("filament_is_support"),
            "filament_is_support",
            id,
        )?
        .unwrap_or(false);
        let filament_id =
            optional_string_get_at(self.values().get("filament_id"), "filament_id", id)?;
        Ok(effective_filament_type(
            filament_id.as_deref(),
            &filament_type,
            is_support,
        ))
    }
}

/// `DynamicPrintConfig::get_filament_type` (`PrintConfig.cpp:10733-10810`):
/// support filaments report `PLA-S`/`PA-S` (from `GFS00`/`GFS01` or the type),
/// with `Sup.PLA`/`Sup.PA` as the displayed type.
pub(crate) fn effective_filament_type(
    filament_id: Option<&str>,
    filament_type: &str,
    is_support: bool,
) -> FilamentTypeDisplay {
    if !is_support {
        return display(filament_type, filament_type);
    }
    let (value, shown) = match filament_id {
        Some("GFS00") => ("PLA-S", "Sup.PLA"),
        Some("GFS01") => ("PA-S", "Sup.PA"),
        _ => match filament_type {
            "PLA" => ("PLA-S", "Sup.PLA"),
            "PA" => ("PA-S", "Sup.PA"),
            other => (other, other),
        },
    };
    display(value, shown)
}

/// `DynamicPrintConfig::get_filament_type` (`PrintConfig.cpp:10733-10800`) over composed
/// project settings; empty when the filament type option is missing or empty.
pub(crate) fn filament_type_display_for_settings(
    settings: &crate::ProjectSettings,
    id: usize,
) -> String {
    let types = &settings.filament.gcode.filament_type.0;
    let Some(filament_type) = types
        .get(id)
        .or_else(|| types.first())
        .filter(|t| !t.is_empty())
    else {
        return String::new();
    };
    let support = &settings.filament.gcode.filament_is_support.0;
    let is_support = support
        .get(id)
        .or_else(|| support.first())
        .is_some_and(|flag| flag.0);
    let ids = &settings.project.gcode.filament_ids.0;
    let filament_id = ids
        .get(id)
        .or_else(|| ids.first())
        .filter(|id| !id.is_empty())
        .map(String::as_str);
    effective_filament_type(filament_id, filament_type, is_support).displayed
}
fn first_string_entry(value: Option<&Value>, key: &str) -> Result<String, SliceError> {
    let Some(value) = value else {
        return Ok(String::new());
    };
    let values = value
        .as_array()
        .ok_or_else(|| SliceError::InvalidInput(format!("{key} must be a string vector")))?;
    let Some(first) = values.first() else {
        return Ok(String::new());
    };
    first
        .as_str()
        .map(ToOwned::to_owned)
        .ok_or_else(|| SliceError::InvalidInput(format!("{key} must contain strings")))
}

fn display(value: &str, displayed: &str) -> FilamentTypeDisplay {
    FilamentTypeDisplay {
        value: value.to_owned(),
        displayed: displayed.to_owned(),
    }
}

fn optional_string_get_at(
    value: Option<&Value>,
    key: &str,
    id: usize,
) -> Result<Option<String>, SliceError> {
    let Some(value) = value else { return Ok(None) };
    let values = value
        .as_array()
        .ok_or_else(|| SliceError::InvalidInput(format!("{key} must be a string vector")))?;
    source_get_at(values, key, id)?
        .as_str()
        .map(|text| Some(text.to_owned()))
        .ok_or_else(|| SliceError::InvalidInput(format!("{key} must contain strings")))
}

fn optional_bool_get_at(
    value: Option<&Value>,
    key: &str,
    id: usize,
) -> Result<Option<bool>, SliceError> {
    let Some(value) = value else { return Ok(None) };
    let values = value
        .as_array()
        .ok_or_else(|| SliceError::InvalidInput(format!("{key} must be a bool vector")))?;
    source_get_at(values, key, id)?
        .as_bool()
        .map(Some)
        .ok_or_else(|| SliceError::InvalidInput(format!("{key} must contain bools")))
}

fn source_get_at<'a>(values: &'a [Value], key: &str, id: usize) -> Result<&'a Value, SliceError> {
    values
        .get(id)
        .or_else(|| values.first())
        .ok_or_else(|| SliceError::InvalidInput(format!("{key} must not be empty")))
}
