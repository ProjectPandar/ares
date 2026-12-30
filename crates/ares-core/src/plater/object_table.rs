//! Object/Part Parameter Table (`GUI_ObjectTable.cpp`, `GUI_ObjectTableSettings.cpp`,
//! `GUI_Factories.cpp`). Opening the dialog builds rows from the model without mutating it
//! (`ObjectTablePanel::load_data`); every committed edit is one undo step in the web layer.

mod edit;
mod input;
mod paste;
mod snapshot;
mod values;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::options::object_table::{ObjectTableColumn, ObjectTableColumnType};
use crate::{PlaterSession, SliceError};

pub use paste::{ObjectTablePasteCell, ObjectTablePasteInput, ObjectTablePastePlan};
pub use snapshot::ObjectTableSnapshot;
pub use values::{
    ObjectTableRowRef, ObjectTableRowType, ObjectTableSort, ObjectTableSortColumn, ObjectTableValue,
};

/// `ObjectGrid::paste_data` (`GUI_ObjectTable.cpp:1133-1135`, `:1161`).
pub const PASTE_SAME_COLUMN_WARNING: &str =
    "One cell can only be copied to one or more cells in the same column.";
pub const PASTE_MULTI_CELL_WARNING: &str = "Copying multiple cells is not supported.";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectTableColumnDef {
    pub key: &'static str,
    pub header: &'static str,
    pub kind: ObjectTableColumnType,
    pub object_only: bool,
    pub icon: bool,
    pub editable: bool,
    pub from_config: bool,
    pub category: &'static str,
    pub decimals: Option<u8>,
    pub target_key: Option<&'static str>,
}

impl ObjectTableColumnDef {
    pub fn from_column(column: ObjectTableColumn) -> Self {
        Self {
            key: column.key(),
            header: column.header(),
            kind: column.value_type(),
            object_only: column.object_only(),
            icon: column.icon(),
            editable: column.editable(),
            from_config: column.from_config(),
            category: column.category(),
            decimals: column.decimals(),
            target_key: column.config_key(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectTableCell {
    pub text: String,
    pub value: Option<ObjectTableValue>,
    pub original: Option<ObjectTableValue>,
    pub modified: bool,
    pub editable: bool,
    pub choices: Option<Vec<String>>,
    pub choice_values: Option<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectTableRow {
    pub object: usize,
    pub volume: Option<usize>,
    pub object_id: u32,
    pub volume_id: Option<u32>,
    pub row_type: ObjectTableRowType,
    pub plate_index: Option<u32>,
    pub cells: Vec<ObjectTableCell>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectTableSidePanel {
    pub categories: Vec<ObjectTableSideCategory>,
    /// Effective inherited values (`m_origin_config`) as serialized option tokens.
    pub inherited: BTreeMap<String, String>,
    /// Target overrides (`config->get()`) as serialized option tokens.
    pub overrides: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectTableSideCategory {
    pub name: String,
    pub options: Vec<ObjectTableSideOption>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectTableSideOption {
    pub key: String,
    pub label: Option<String>,
    pub priority: u32,
    pub modified: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectTableOptionEdit {
    pub key: String,
    #[serde(default)]
    pub value: Option<serde_json::Value>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum ObjectTableRequest {
    Cell {
        object: usize,
        #[serde(default)]
        volume: Option<usize>,
        column: String,
        #[serde(default)]
        value: Option<serde_json::Value>,
    },
    Apply {
        object: usize,
        #[serde(default)]
        volume: Option<usize>,
        category: String,
        edits: Vec<ObjectTableOptionEdit>,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectTableOutcome {
    pub changed: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}

impl ObjectTableOutcome {
    fn changed(changed: bool) -> Self {
        Self {
            changed: usize::from(changed),
            warning: None,
        }
    }
}

impl PlaterSession {
    /// The dialog's rows, columns and choices. `sort` defaults to `sort_by_default`.
    pub fn object_table(
        &self,
        sort: Option<ObjectTableSort>,
    ) -> Result<ObjectTableSnapshot, SliceError> {
        snapshot::snapshot(self, sort.unwrap_or_default())
    }

    /// The selected cell's side settings (`ObjectTableSettings::update_settings_list`).
    pub fn object_table_side_panel(
        &self,
        row: ObjectTableRowRef,
        category: &str,
    ) -> Result<ObjectTableSidePanel, SliceError> {
        snapshot::side_panel(self, row, category)
    }

    /// One grid cell edit; `false` when the text/value is refused and the old value stays.
    pub fn object_table_edit_cell(
        &mut self,
        row: ObjectTableRowRef,
        column: ObjectTableColumn,
        value: Option<serde_json::Value>,
    ) -> Result<bool, SliceError> {
        edit::edit_cell(self, row, column, value)
    }

    /// Applies the final edits of one `Tab::on_value_change` rule evaluation to the row's config,
    /// with the object-to-part reload of `category` (`ObjectGridTable::reload_cell_data`).
    pub fn object_table_apply(
        &mut self,
        row: ObjectTableRowRef,
        category: &str,
        edits: &[ObjectTableOptionEdit],
    ) -> Result<usize, SliceError> {
        edit::apply_edits(self, row, category, edits)
    }

    /// The paste cells/warning before applying, used by the web rule pass.
    pub fn object_table_paste_plan(
        &self,
        input: &ObjectTablePasteInput<'_>,
    ) -> Result<ObjectTablePastePlan, SliceError> {
        paste::plan(self, input)
    }

    /// Parses and applies one wasm table request; returns changed count and warnings.
    pub fn object_table_request(
        &mut self,
        request_json: &str,
    ) -> Result<ObjectTableOutcome, SliceError> {
        let request: ObjectTableRequest = serde_json::from_str(request_json)
            .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
        match request {
            ObjectTableRequest::Cell {
                object,
                volume,
                column,
                value,
            } => {
                let column = parse_column(&column)?;
                let row = ObjectTableRowRef { object, volume };
                Ok(ObjectTableOutcome::changed(
                    self.object_table_edit_cell(row, column, value)?,
                ))
            }
            ObjectTableRequest::Apply {
                object,
                volume,
                category,
                edits,
            } => {
                let row = ObjectTableRowRef { object, volume };
                let changed = self.object_table_apply(row, &category, &edits)?;
                Ok(ObjectTableOutcome {
                    changed,
                    warning: None,
                })
            }
        }
    }
}

fn parse_column(key: &str) -> Result<ObjectTableColumn, SliceError> {
    ObjectTableColumn::from_key(key)
        .ok_or_else(|| SliceError::InvalidInput(format!("unknown object table column {key}")))
}
