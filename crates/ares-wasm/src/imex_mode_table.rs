//! Printer settings IMEX mode table: the finished camelCase table and one-action updates.
use wasm_bindgen::prelude::*;

use ares_core::arrangement::imex_mode_table::{
    ImexModeTable, ImexModeTableAction, ImexModeTableInput, apply_imex_mode_action, imex_mode_table,
};

#[wasm_bindgen(js_name = imexModeTable)]
pub fn imex_mode_table_wasm(input_json: &str) -> Result<String, JsValue> {
    let input: ImexModeTableInput =
        serde_json::from_str(input_json).map_err(|error| JsValue::from_str(&error.to_string()))?;
    serde_json::to_string(&imex_mode_table(input))
        .map_err(|error| JsValue::from_str(&error.to_string()))
}

#[wasm_bindgen(js_name = imexModeTableAction)]
pub fn imex_mode_table_action_wasm(table_json: &str, action_json: &str) -> Result<String, JsValue> {
    let table: ImexModeTable =
        serde_json::from_str(table_json).map_err(|error| JsValue::from_str(&error.to_string()))?;
    let action: ImexModeTableAction =
        serde_json::from_str(action_json).map_err(|error| JsValue::from_str(&error.to_string()))?;
    let update = apply_imex_mode_action(&table, action)
        .map_err(|error| JsValue::from_str(&error.to_string()))?;
    serde_json::to_string(&update).map_err(|error| JsValue::from_str(&error.to_string()))
}
