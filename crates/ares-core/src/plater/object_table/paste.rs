use serde::{Deserialize, Serialize};

use crate::options::object_table::{ObjectTableColumn, ObjectTableColumnType};
use crate::{PlaterSession, ProjectVolumeType, SliceError};

use super::edit::{edit_cell, parse_bool, parse_filament};
use super::values::{ObjectTableRowRef, typed_int, typed_number, within_bounds};
use super::{ObjectTableOutcome, PASTE_MULTI_CELL_WARNING, PASTE_SAME_COLUMN_WARNING};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectTablePasteCell {
    pub row: ObjectTableRowRef,
    pub value: serde_json::Value,
}

#[derive(Clone, Copy, Debug)]
pub struct ObjectTablePasteInput<'a> {
    pub rows: &'a [ObjectTableRowRef],
    pub column: ObjectTableColumn,
    pub text: &'a str,
    pub source_rows: usize,
    pub source_cols: usize,
    pub source_column: Option<ObjectTableColumn>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectTablePastePlan {
    pub warning: Option<String>,
    pub cells: Vec<ObjectTablePasteCell>,
}

pub(super) fn plan(
    session: &PlaterSession,
    input: &ObjectTablePasteInput<'_>,
) -> Result<ObjectTablePastePlan, SliceError> {
    let ObjectTablePasteInput {
        rows,
        column,
        text,
        source_rows,
        source_cols,
        source_column,
    } = *input;
    if text.is_empty() {
        return Ok(ObjectTablePastePlan::default());
    }
    if source_rows.max(1) != 1 || source_cols.max(1) != 1 {
        return Ok(ObjectTablePastePlan {
            warning: Some(PASTE_MULTI_CELL_WARNING.to_owned()),
            cells: Vec::new(),
        });
    }
    if source_column.is_some_and(|source| source != column) {
        return Ok(ObjectTablePastePlan {
            warning: Some(PASTE_SAME_COLUMN_WARNING.to_owned()),
            cells: Vec::new(),
        });
    }
    let Some(source) = first_cell(text) else {
        return Ok(ObjectTablePastePlan::default());
    };
    let project = session.project();
    let slots = session.filament_slots().slots;
    let choices = super::values::filament_choices(&slots);
    let mut cells = Vec::new();
    for &row in rows {
        let Some(object) = project.objects().get(row.object) else {
            continue;
        };
        if let Some(volume) = row.volume
            && volume >= object.volumes().len()
        {
            continue;
        }
        if row.volume.is_some() && column.object_only() {
            continue;
        }
        if !column.editable() || column.icon() {
            continue;
        }
        if let Some(volume) = row.volume
            && column == ObjectTableColumn::Filament
            && !matches!(
                object.volumes()[volume].volume_type(),
                ProjectVolumeType::ModelPart | ProjectVolumeType::ParameterModifier
            )
        {
            continue;
        }
        if matches!(
            column,
            ObjectTableColumn::Printable | ObjectTableColumn::Name | ObjectTableColumn::Filament
        ) {
            let value = match column {
                ObjectTableColumn::Printable => {
                    match parse_bool(&serde_json::Value::String(source.clone())) {
                        Some(value) => serde_json::Value::Bool(value),
                        None => continue,
                    }
                }
                ObjectTableColumn::Name => serde_json::Value::String(source.clone()),
                _ => {
                    let count = slots.len().max(1) as i32;
                    match parse_filament(
                        &serde_json::Value::String(source.clone()),
                        count,
                        &choices,
                    ) {
                        Some(slot) => serde_json::json!(slot),
                        None => continue,
                    }
                }
            };
            cells.push(ObjectTablePasteCell { row, value });
            continue;
        }
        let Some(key) = column.config_key() else {
            continue;
        };
        if row.volume.is_some() && !crate::part_accepts(key) {
            continue;
        }
        if row.volume.is_none() && !crate::object_accepts(key) {
            continue;
        }
        let value = match column.value_type() {
            ObjectTableColumnType::Bool => {
                match parse_bool(&serde_json::Value::String(source.clone())) {
                    Some(value) => serde_json::Value::Bool(value),
                    None => continue,
                }
            }
            ObjectTableColumnType::Int => {
                let value = serde_json::Value::String(source.clone());
                let Some(number) = typed_int(column, &value) else {
                    continue;
                };
                if !within_bounds(key, number as f64) {
                    continue;
                }
                serde_json::json!(number)
            }
            ObjectTableColumnType::Float | ObjectTableColumnType::Percent => {
                let value = serde_json::Value::String(source.clone());
                let Some(number) = typed_number(column, &value) else {
                    continue;
                };
                if !within_bounds(key, number)
                    || (key == "sparse_infill_density" && !(0.0..=100.0).contains(&number))
                {
                    continue;
                }
                serde_json::json!(number)
            }
            ObjectTableColumnType::Enum => {
                if !ObjectTableColumn::brim_choices().contains(&source.as_str())
                    && !ObjectTableColumn::brim_values().contains(&source.as_str())
                {
                    continue;
                }
                serde_json::Value::String(source.clone())
            }
            ObjectTableColumnType::String => continue,
        };
        cells.push(ObjectTablePasteCell { row, value });
    }
    Ok(ObjectTablePastePlan {
        warning: None,
        cells,
    })
}

pub(super) fn paste(
    session: &mut PlaterSession,
    input: &ObjectTablePasteInput<'_>,
) -> Result<ObjectTableOutcome, SliceError> {
    let plan = plan(session, input)?;
    if let Some(warning) = plan.warning {
        return Ok(ObjectTableOutcome {
            changed: 0,
            warning: Some(warning),
        });
    }
    let mut changed = 0;
    let column = input.column;
    for cell in plan.cells {
        if edit_cell(session, cell.row, column, Some(cell.value))? {
            changed += 1;
        }
    }
    Ok(ObjectTableOutcome {
        changed,
        warning: None,
    })
}

fn first_cell(text: &str) -> Option<String> {
    for line in text.split('\n') {
        if line.is_empty() {
            continue;
        }
        for part in line.split('\t') {
            if part.is_empty() {
                continue;
            }
            let trimmed = part.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_owned());
            }
        }
    }
    None
}
