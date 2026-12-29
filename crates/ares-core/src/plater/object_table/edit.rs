use std::collections::BTreeMap;

use crate::options::object_table::{ObjectTableColumn, ObjectTableColumnType};
use crate::{PlaterSession, Project, ProjectVolumeType, SliceError};

use super::ObjectTableOptionEdit;

mod reload;

use super::values::{
    ObjectTableRowRef, encode_typed, filament_choices, global_tokens, same_value, token_for_number,
    typed_int, typed_number, within_bounds,
};
use reload::reload_category;

pub(super) fn edit_cell(
    session: &mut PlaterSession,
    row: ObjectTableRowRef,
    column: ObjectTableColumn,
    value: Option<serde_json::Value>,
) -> Result<bool, SliceError> {
    validate_row(session.project(), row)?;
    if row.volume.is_some() && column.object_only() {
        return Ok(false);
    }
    if column.icon() {
        return reset_cell(session, row, column);
    }
    let Some(value) = value else {
        return Ok(false);
    };
    match column {
        ObjectTableColumn::Printable => {
            if row.volume.is_some() {
                return Ok(false);
            }
            let Some(printable) = parse_bool(&value) else {
                return Ok(false);
            };
            let Some(object) = session.project.objects().get(row.object) else {
                return Ok(false);
            };
            if object.instances().is_empty() {
                return Ok(false);
            }
            session
                .project
                .set_instance_printable(row.object, 0, printable);
            Ok(true)
        }
        ObjectTableColumn::PlateIndex => Ok(false),
        ObjectTableColumn::Name => {
            let Some(text) = value.as_str() else {
                return Ok(false);
            };
            if let Some(volume) = row.volume {
                let name = text.trim_start_matches(' ').to_owned();
                let current = session.project.objects()[row.object].volumes()[volume]
                    .name()
                    .trim_start_matches(' ')
                    .to_owned();
                if current == name {
                    return Ok(false);
                }
                session.project.set_volume_name(row.object, volume, name)?;
                Ok(true)
            } else {
                if session.project.objects()[row.object].name() == text {
                    return Ok(false);
                }
                session.project.set_object_name(row.object, text.to_owned());
                Ok(true)
            }
        }
        ObjectTableColumn::Filament => edit_filament(session, row, &value),
        _ => edit_config_cell(session, row, column, &value),
    }
}

fn validate_row(project: &Project, row: ObjectTableRowRef) -> Result<(), SliceError> {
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

pub(super) fn parse_bool(value: &serde_json::Value) -> Option<bool> {
    match value {
        serde_json::Value::Bool(value) => Some(*value),
        serde_json::Value::String(text) => match text.trim() {
            "1" | "true" => Some(true),
            "0" | "false" => Some(false),
            _ => None,
        },
        serde_json::Value::Number(number) => number.as_i64().map(|value| value == 1),
        _ => None,
    }
}

fn edit_filament(
    session: &mut PlaterSession,
    row: ObjectTableRowRef,
    value: &serde_json::Value,
) -> Result<bool, SliceError> {
    let slots = session.filament_slots().slots;
    let count = slots.len().max(1) as i32;
    let choices = filament_choices(&slots);
    let Some(slot) = parse_filament(value, count, &choices) else {
        return Ok(false);
    };
    if let Some(volume) = row.volume {
        let object = &session.project.objects()[row.object];
        let Some(item) = object.volumes().get(volume) else {
            return Ok(false);
        };
        if !matches!(
            item.volume_type(),
            ProjectVolumeType::ModelPart | ProjectVolumeType::ParameterModifier
        ) {
            return Ok(false);
        }
    }
    let object = row.object;
    let object_slot = session.project.objects()[object]
        .filament()
        .filter(|&value| value != 0)
        .unwrap_or(1);
    let changed = match row.volume {
        None => session.project.objects()[object].filament() != Some(slot),
        Some(volume) => {
            let desired = if slot == object_slot {
                None
            } else {
                Some(slot)
            };
            session.project.objects()[object].volumes()[volume].filament() != desired
        }
    };
    let mut edits = std::mem::take(&mut session.filament_edits);
    let result = session
        .project
        .set_table_filament(object, row.volume, slot, &mut edits);
    session.filament_edits = edits;
    result?;
    Ok(changed || row.volume.is_none())
}

pub(super) fn parse_filament(
    value: &serde_json::Value,
    count: i32,
    choices: &[String],
) -> Option<i32> {
    let slot = match value {
        serde_json::Value::Number(number) => number.as_i64()? as i32,
        serde_json::Value::String(text) => {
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

fn edit_config_cell(
    session: &mut PlaterSession,
    row: ObjectTableRowRef,
    column: ObjectTableColumn,
    value: &serde_json::Value,
) -> Result<bool, SliceError> {
    let Some(key) = column.config_key() else {
        return Ok(false);
    };
    if row.volume.is_some() && !crate::part_table_key(key) {
        return Ok(false);
    }
    if row.volume.is_none() && !crate::object_table_key(key) {
        return Ok(false);
    }
    let global = global_tokens(session.project())?;
    let origin = origin_token(session.project(), row, key, &global);
    let token = match column.value_type() {
        ObjectTableColumnType::Bool => {
            let Some(flag) = parse_bool(value) else {
                return Ok(false);
            };
            encode_typed(key, &serde_json::json!(flag))?
        }
        ObjectTableColumnType::Int => {
            let Some(number) = typed_int(column, value) else {
                return Ok(false);
            };
            if !within_bounds(key, number as f64) {
                return Ok(false);
            }
            encode_typed(key, &serde_json::json!(number))?
        }
        ObjectTableColumnType::Float | ObjectTableColumnType::Percent => {
            let Some(number) = typed_number(column, value) else {
                return Ok(false);
            };
            if !within_bounds(key, number)
                || (key == "sparse_infill_density" && !(0.0..=100.0).contains(&number))
            {
                return Ok(false);
            }
            token_for_number(column, number)?
        }
        ObjectTableColumnType::Enum => {
            let Some(text) = value.as_str() else {
                return Ok(false);
            };
            let token = ObjectTableColumn::brim_choices()
                .iter()
                .position(|&label| label == text)
                .map(|index| ObjectTableColumn::brim_values()[index])
                .or_else(|| {
                    ObjectTableColumn::brim_values()
                        .iter()
                        .copied()
                        .find(|&token| token == text)
                });
            let Some(token) = token else {
                return Ok(false);
            };
            token.to_owned()
        }
        ObjectTableColumnType::String => return Ok(false),
    };
    let same = same_value(key, &token, &origin);
    let stored = if same { None } else { Some(token) };
    session
        .project
        .set_table_option(row.object, row.volume, key, stored.as_deref())?;
    if column.category() != "All" {
        reload_category(&mut session.project, row, column.category(), &global)?;
    }
    Ok(true)
}

pub(super) fn apply_edits(
    session: &mut PlaterSession,
    row: ObjectTableRowRef,
    category: &str,
    edits: &[ObjectTableOptionEdit],
) -> Result<usize, SliceError> {
    validate_row(session.project(), row)?;
    let global = global_tokens(session.project())?;
    let mut changed = 0;
    for edit in edits {
        if edit.key == "extruder" {
            if let Some(value) = &edit.value {
                if edit_filament(session, row, value)? {
                    changed += 1;
                }
            }
            continue;
        }
        let token = match &edit.value {
            Some(value) => {
                let encoded = encode_typed(&edit.key, value)?;
                let origin = origin_token(session.project(), row, &edit.key, &global);
                (!same_value(&edit.key, &encoded, &origin)).then_some(encoded)
            }
            None => None,
        };
        session
            .project
            .set_table_option(row.object, row.volume, &edit.key, token.as_deref())?;
        changed += 1;
    }
    if category != "All" {
        reload_category(&mut session.project, row, category, &global)?;
    }
    Ok(changed)
}

pub(super) fn reset_cell(
    session: &mut PlaterSession,
    row: ObjectTableRowRef,
    column: ObjectTableColumn,
) -> Result<bool, SliceError> {
    validate_row(session.project(), row)?;
    if row.volume.is_some() && column.object_only() {
        return Ok(false);
    }
    let target = column.value_column();
    let Some(key) = target.config_key() else {
        return Ok(false);
    };
    if !target.from_config() {
        return Ok(false);
    }
    if row.volume.is_some() && !crate::part_table_key(key) {
        return Ok(false);
    }
    if row.volume.is_none() && !crate::object_table_key(key) {
        return Ok(false);
    }
    let global = global_tokens(session.project())?;
    let origin = origin_token(session.project(), row, key, &global);
    let current = target_token(session.project(), row, key).unwrap_or_else(|| origin.clone());
    if same_value(key, &current, &origin) {
        return Ok(false);
    }
    session
        .project
        .set_table_option(row.object, row.volume, key, None)?;
    if target.category() != "All" {
        reload_category(&mut session.project, row, target.category(), &global)?;
    }
    Ok(true)
}

fn target_token(project: &Project, row: ObjectTableRowRef, key: &str) -> Option<String> {
    if let Some(volume) = row.volume {
        project
            .table_volume_options(row.object, volume)
            .get(key)
            .cloned()
    } else {
        project.table_object_options(row.object).get(key).cloned()
    }
}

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
