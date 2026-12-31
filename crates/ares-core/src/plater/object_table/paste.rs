use serde::{Deserialize, Serialize};

use crate::options::object_table::ObjectTableColumn;
use crate::{PlaterSession, SliceError};

use super::input::parse_cell;
use super::values::ObjectTableRowRef;
use super::{PASTE_MULTI_CELL_WARNING, PASTE_SAME_COLUMN_WARNING};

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
    let mut cells = Vec::new();
    for &row in rows {
        let Some(value) = parse_cell(
            session,
            row,
            column,
            &serde_json::Value::String(source.clone()),
        )?
        else {
            continue;
        };
        cells.push(ObjectTablePasteCell { row, value });
    }
    Ok(ObjectTablePastePlan {
        warning: None,
        cells,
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
