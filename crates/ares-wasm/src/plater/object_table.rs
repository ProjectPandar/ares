use ares_core::{
    ObjectTableColumn, ObjectTablePasteInput, ObjectTableRequest, ObjectTableRowRef,
    ObjectTableSort,
};
use wasm_bindgen::prelude::*;

use super::PlaterSession;

#[wasm_bindgen]
impl PlaterSession {
    /// The Object/Part Parameter Table snapshot as JSON (`ObjectTablePanel::load_data`).
    #[wasm_bindgen(js_name = objectTable)]
    pub fn object_table(&self, sort_json: Option<String>) -> Result<String, JsValue> {
        let sort = sort_json
            .map(|json| serde_json::from_str::<ObjectTableSort>(&json))
            .transpose()
            .map_err(super::js_error)?;
        let snapshot = self.session.object_table(sort).map_err(super::js_error)?;
        serde_json::to_string(&snapshot).map_err(super::js_error)
    }

    /// The selected cell's side settings as JSON.
    #[wasm_bindgen(js_name = objectTableSidePanel)]
    pub fn object_table_side_panel(
        &self,
        row_json: &str,
        category: &str,
    ) -> Result<String, JsValue> {
        let row: ObjectTableRowRef = serde_json::from_str(row_json).map_err(super::js_error)?;
        let panel = self
            .session
            .object_table_side_panel(row, category)
            .map_err(super::js_error)?;
        serde_json::to_string(&panel).map_err(super::js_error)
    }

    /// Applies one table request (cell, apply, reset, paste) and returns its outcome JSON.
    #[wasm_bindgen(js_name = objectTableRequest)]
    pub fn object_table_request(&mut self, request_json: &str) -> Result<String, JsValue> {
        let outcome = self
            .session
            .object_table_request(request_json)
            .map_err(super::js_error)?;
        serde_json::to_string(&outcome).map_err(super::js_error)
    }

    /// The paste plan (warning or typed cells) as JSON.
    #[wasm_bindgen(js_name = objectTablePastePlan)]
    pub fn object_table_paste_plan(&self, request_json: &str) -> Result<String, JsValue> {
        let request: ObjectTableRequest =
            serde_json::from_str(request_json).map_err(super::js_error)?;
        let ObjectTableRequest::Paste {
            rows,
            column,
            text,
            source_rows,
            source_cols,
            source_column,
        } = request
        else {
            return Err(super::js_error("expected a paste request"));
        };
        let column = ObjectTableColumn::from_key(&column)
            .ok_or_else(|| super::js_error("unknown column"))?;
        let source_column = match source_column.as_deref() {
            Some(key) => Some(
                ObjectTableColumn::from_key(key)
                    .ok_or_else(|| super::js_error("unknown column"))?,
            ),
            None => None,
        };
        let plan = self
            .session
            .object_table_paste_plan(&ObjectTablePasteInput {
                rows: &rows,
                column,
                text: &text,
                source_rows,
                source_cols,
                source_column,
            })
            .map_err(super::js_error)?;
        serde_json::to_string(&plan).map_err(super::js_error)
    }
}
