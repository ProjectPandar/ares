use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::options::object_table::{ObjectTableColumn, ObjectTableColumnType};
use crate::options::{
    collect_config_entries_tolerant, decode_config_value_by_key, encode_config_value_by_key,
};
use crate::{Project, SliceError};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ObjectTableRowType {
    Object,
    Volume,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectTableRowRef {
    pub object: usize,
    #[serde(default)]
    pub volume: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ObjectTableValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ObjectTableSortColumn {
    #[default]
    Default,
    Name,
    Filament,
    Plate,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectTableSort {
    #[serde(default)]
    pub column: ObjectTableSortColumn,
    #[serde(default)]
    pub descending: bool,
}

/// The process option tokens of the loaded project (`DynamicPrintConfig` view).
pub(super) fn global_tokens(project: &Project) -> Result<BTreeMap<String, String>, SliceError> {
    let entries = collect_config_entries_tolerant(project.settings())
        .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
    Ok(entries
        .into_iter()
        .filter(|entry| crate::profiles::is_print_option(&entry.key))
        .map(|entry| (entry.key, entry.token))
        .collect())
}

pub(super) fn decode_token(key: &str, token: &str) -> Result<serde_json::Value, SliceError> {
    let decoded = decode_config_value_by_key(key, token).map_err(SliceError::InvalidInput)?;
    serde_json::from_str(&decoded).map_err(|error| SliceError::InvalidInput(error.to_string()))
}

pub(super) fn encode_typed(key: &str, value: &serde_json::Value) -> Result<String, SliceError> {
    let typed = serde_json::to_string(value)
        .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
    encode_config_value_by_key(key, &typed).map_err(SliceError::InvalidInput)
}

pub(super) fn format_float(value: f64) -> String {
    format!("{value:.2}")
}

pub(super) fn short_filament(index: usize, choice: &str) -> String {
    let label = if choice.contains("PLA") {
        "PLA"
    } else if choice.contains("ABS") {
        "ABS"
    } else if choice.contains("PETG") {
        "PETG"
    } else if choice.contains("TPU") {
        "TPU"
    } else {
        return choice.to_owned();
    };
    format!("{}: {label}", index + 1)
}

pub(super) fn filament_choices(slots: &[crate::FilamentSlot]) -> Vec<String> {
    slots
        .iter()
        .enumerate()
        .map(|(index, slot)| format!("{}: {}", index + 1, slot.preset))
        .collect()
}

pub(super) fn filament_text(slot: i32, choices: &[String]) -> String {
    if choices.is_empty() {
        return String::new();
    }
    let index = if slot > 0 { (slot - 1) as usize } else { 0 };
    choices
        .get(index)
        .map_or_else(String::new, |choice| short_filament(index, choice))
}

pub(super) fn token_number(value: &serde_json::Value) -> Option<f64> {
    match value {
        serde_json::Value::Number(number) => number.as_f64(),
        serde_json::Value::Array(values) => values.first().and_then(token_number),
        _ => None,
    }
}

/// Formats one serialized token for a value column, returning its display text and typed value.
pub(super) fn format_token(
    column: ObjectTableColumn,
    token: &str,
    filament_choices: &[String],
) -> Result<(String, ObjectTableValue), SliceError> {
    let key = column.config_key().unwrap_or(column.key());
    let decoded = decode_token(key, token)?;
    match column.value_type() {
        ObjectTableColumnType::Bool => {
            let value = decoded.as_bool().unwrap_or(false);
            Ok(("-".to_owned(), ObjectTableValue::Bool(value)))
        }
        ObjectTableColumnType::Int => {
            let value = decoded.as_i64().unwrap_or_default();
            Ok((value.to_string(), ObjectTableValue::Int(value)))
        }
        ObjectTableColumnType::Float => {
            let value = token_number(&decoded).unwrap_or(f64::NAN);
            Ok((format_float(value), ObjectTableValue::Float(value)))
        }
        ObjectTableColumnType::Percent => {
            let value = token_number(&decoded).unwrap_or(f64::NAN);
            Ok((format_float(value), ObjectTableValue::Float(value)))
        }
        ObjectTableColumnType::String => {
            let text = decoded.as_str().unwrap_or_default().to_owned();
            Ok((text.clone(), ObjectTableValue::String(text)))
        }
        ObjectTableColumnType::Enum if column == ObjectTableColumn::Filament => {
            let slot = decoded.as_i64().unwrap_or(1) as i32;
            let display_slot = if slot > 0 { slot } else { 1 };
            Ok((
                filament_text(display_slot, filament_choices),
                ObjectTableValue::Int(i64::from(display_slot)),
            ))
        }
        ObjectTableColumnType::Enum => {
            let token = decoded.as_str().unwrap_or_default();
            let text = ObjectTableColumn::brim_values()
                .iter()
                .position(|&value| value == token)
                .map_or_else(String::new, |index| {
                    ObjectTableColumn::brim_choices()[index].to_owned()
                });
            Ok((text, ObjectTableValue::String(token.to_owned())))
        }
    }
}

pub(super) fn typed_number(_column: ObjectTableColumn, value: &serde_json::Value) -> Option<f64> {
    let number = match value {
        serde_json::Value::Number(number) => number.as_f64()?,
        serde_json::Value::String(text) => text.trim().parse::<f64>().ok()?,
        _ => return None,
    };
    number.is_finite().then_some(number)
}

pub(super) fn typed_int(_column: ObjectTableColumn, value: &serde_json::Value) -> Option<i64> {
    let number = match value {
        serde_json::Value::Number(number) => number.as_i64()?,
        serde_json::Value::String(text) => text.trim().parse::<i64>().ok()?,
        _ => return None,
    };
    Some(number)
}

pub(super) fn within_bounds(key: &str, value: f64) -> bool {
    let Some(metadata) = crate::option_metadata(key) else {
        return true;
    };
    metadata.min.is_none_or(|min| value >= min) && metadata.max.is_none_or(|max| value <= max)
}

pub(super) fn token_for_number(
    column: ObjectTableColumn,
    value: f64,
) -> Result<String, SliceError> {
    let key = column.config_key().unwrap_or(column.key());
    match column.value_type() {
        ObjectTableColumnType::Int => encode_typed(key, &serde_json::json!(value as i64)),
        // `outer_wall_speed` is `ConfigOptionFloatsNullable`; only slot 0 is edited.
        ObjectTableColumnType::Float if key == "outer_wall_speed" => {
            encode_typed(key, &serde_json::json!([value]))
        }
        _ => encode_typed(key, &serde_json::json!(value)),
    }
}

/// Typed equality of two serialized tokens (`ConfigOption::operator==`).
pub(super) fn same_value(key: &str, left: &str, right: &str) -> bool {
    match (decode_token(key, left), decode_token(key, right)) {
        (Ok(left), Ok(right)) => left == right,
        _ => left == right,
    }
}
