use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::options::object_table::{ObjectTableColumn, ObjectTableColumnType};
use crate::{PlaterSession, Project, ProjectVolumeType, SliceError};

use super::values::{
    ObjectTableRowRef, decode_token, encode_typed, filament_choices, global_tokens, same_value,
    typed_int, typed_number, within_bounds,
};

pub(super) fn validate_row(project: &Project, row: ObjectTableRowRef) -> Result<(), SliceError> {
    let object = project
        .objects()
        .get(row.object)
        .ok_or_else(|| SliceError::InvalidInput(format!("no object {}", row.object)))?;
    if let Some(volume) = row.volume
        && volume >= object.volumes().len()
    {
        return Err(SliceError::InvalidInput("no model volume".into()));
    }
    Ok(())
}

pub(super) fn parse_bool(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(value) => Some(*value),
        Value::String(text) => match text.trim() {
            "1" | "true" => Some(true),
            "0" | "false" => Some(false),
            _ => None,
        },
        Value::Number(number) => number.as_i64().map(|value| value == 1),
        _ => None,
    }
}

pub(super) fn parse_filament(value: &Value, count: i32, choices: &[String]) -> Option<i32> {
    let slot = match value {
        Value::Number(number) => number.as_i64()? as i32,
        Value::String(text) => {
            let trimmed = text.trim();
            if let Some(prefix) = trimmed.split(':').next()
                && let Ok(slot) = prefix.trim().parse::<i32>()
            {
                slot
            } else {
                let prefix: String = trimmed.chars().take(2).collect();
                let index = choices
                    .iter()
                    .position(|choice| choice.chars().take(2).collect::<String>() == prefix)?;
                index as i32 + 1
            }
        }
        _ => return None,
    };
    (1..=count).contains(&slot).then_some(slot)
}

fn parse_config_value(column: ObjectTableColumn, value: &Value, key: &str) -> Option<Value> {
    match column.value_type() {
        ObjectTableColumnType::Bool => parse_bool(value).map(|flag| json!(flag)),
        ObjectTableColumnType::Int => {
            let number = typed_int(value)?;
            within_bounds(key, number as f64).then(|| json!(number))
        }
        ObjectTableColumnType::Float | ObjectTableColumnType::Percent => {
            let number = typed_number(value)?;
            if !within_bounds(key, number)
                || (key == "sparse_infill_density" && !(0.0..=100.0).contains(&number))
            {
                return None;
            }
            Some(json!(number))
        }
        ObjectTableColumnType::Enum => value.as_str().and_then(|text| {
            ObjectTableColumn::brim_choices()
                .iter()
                .position(|&label| label == text)
                .map(|index| json!(ObjectTableColumn::brim_values()[index]))
                .or_else(|| {
                    ObjectTableColumn::brim_values()
                        .iter()
                        .copied()
                        .find(|&token| token == text)
                        .map(|token| json!(token))
                })
        }),
        ObjectTableColumnType::String => None,
    }
}

/// Parses and validates one typed or pasted cell value (`ObjectGridTable::SetValue`).
pub(super) fn parse_cell(
    session: &PlaterSession,
    row: ObjectTableRowRef,
    column: ObjectTableColumn,
    value: &Value,
) -> Result<Option<Value>, SliceError> {
    let project = session.project();
    validate_row(project, row)?;
    if row.volume.is_some() && column.object_only() {
        return Ok(None);
    }
    if !column.editable() {
        return Ok(None);
    }
    match column {
        ObjectTableColumn::Printable => {
            if row.volume.is_some() {
                return Ok(None);
            }
            Ok(parse_bool(value).map(|flag| json!(flag)))
        }
        ObjectTableColumn::PlateIndex => Ok(None),
        ObjectTableColumn::Name => Ok(value.as_str().map(|text| json!(text))),
        ObjectTableColumn::Filament => {
            if let Some(volume) = row.volume {
                let item = &project.objects()[row.object].volumes()[volume];
                if !matches!(
                    item.volume_type(),
                    ProjectVolumeType::ModelPart | ProjectVolumeType::ParameterModifier
                ) {
                    return Ok(None);
                }
            }
            let choices = filament_choices(&session.filament_slots().slots);
            let count = choices.len().max(1) as i32;
            Ok(parse_filament(value, count, &choices).map(|slot| json!(slot)))
        }
        _ => {
            let Some(key) = column.config_key() else {
                return Ok(None);
            };
            if row.volume.is_some() && !crate::part_table_key(key) {
                return Ok(None);
            }
            if row.volume.is_none() && !crate::object_table_key(key) {
                return Ok(None);
            }
            let parsed = parse_config_value(column, value, key);
            Ok(parsed)
        }
    }
}

/// Effective target (override) token of one key, if present.
pub(super) fn target_token(project: &Project, row: ObjectTableRowRef, key: &str) -> Option<String> {
    if let Some(volume) = row.volume {
        project
            .table_volume_options(row.object, volume)
            .get(key)
            .cloned()
    } else {
        project.table_object_options(row.object).get(key).cloned()
    }
}

/// Inherited/origin token of one key for this row.
pub(super) fn origin_token(
    project: &Project,
    row: ObjectTableRowRef,
    key: &str,
    global: &BTreeMap<String, String>,
) -> String {
    let global_token = global.get(key).cloned().or_else(|| {
        crate::option_definition(key).map(|definition| definition.default_wire_value.to_owned())
    });
    if row.volume.is_some() {
        project
            .table_object_options(row.object)
            .get(key)
            .cloned()
            .or(global_token)
            .unwrap_or_default()
    } else {
        global_token.unwrap_or_default()
    }
}

/// Encodes one parsed value for a config column; `None` erases when equal to the origin.
pub(super) fn encode_cell(
    project: &Project,
    row: ObjectTableRowRef,
    column: ObjectTableColumn,
    global: &BTreeMap<String, String>,
    parsed: &Value,
) -> Result<Option<String>, SliceError> {
    let key = column.config_key().expect("config column");
    let origin = origin_token(project, row, key, global);
    let token = if key == "outer_wall_speed" {
        let effective = target_token(project, row, key).unwrap_or_else(|| origin.clone());
        let decoded = decode_token(key, &effective)?;
        let mut list = match decoded {
            Value::Array(items) => items,
            other => vec![other],
        };
        if list.is_empty() {
            list.push(Value::Null);
        }
        list[0] = parsed.clone();
        encode_typed(key, &Value::Array(list))?
    } else {
        encode_typed(key, parsed)?
    };
    Ok((!same_value(key, &token, &origin)).then_some(token))
}

pub(super) fn encode_side_edit(
    project: &Project,
    row: ObjectTableRowRef,
    key: &str,
    global: &BTreeMap<String, String>,
    value: &Value,
) -> Result<Option<String>, SliceError> {
    if let Some(column) = ObjectTableColumn::ALL
        .into_iter()
        .find(|column| column.config_key() == Some(key))
    {
        if let Some(parsed) = parse_cell_from_project(project, row, column, value)? {
            return encode_cell(project, row, column, global, &parsed);
        }
        return Ok(None);
    }
    let encoded = encode_typed(key, value)?;
    let origin = origin_token(project, row, key, global);
    Ok((!same_value(key, &encoded, &origin)).then_some(encoded))
}

fn parse_cell_from_project(
    project: &Project,
    row: ObjectTableRowRef,
    column: ObjectTableColumn,
    value: &Value,
) -> Result<Option<Value>, SliceError> {
    validate_row(project, row)?;
    if row.volume.is_some() && column.object_only() || !column.editable() {
        return Ok(None);
    }
    let Some(key) = column.config_key() else {
        return Ok(None);
    };
    if row.volume.is_some() && !crate::part_table_key(key) {
        return Ok(None);
    }
    if row.volume.is_none() && !crate::object_table_key(key) {
        return Ok(None);
    }
    let parsed = parse_config_value(column, value, key);
    Ok(parsed)
}

pub(super) fn global_for(project: &Project) -> Result<BTreeMap<String, String>, SliceError> {
    global_tokens(project)
}
