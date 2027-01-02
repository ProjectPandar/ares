//! Plate Settings window's bed type and print sequence rows
//! (`Plater.cpp:23296-23334`, `PartPlate.cpp:286-358`).

use ares_core::{ProcessPrintSequence, ProjectBedType};
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

fn bed_type(value: Option<String>) -> Result<Option<ProjectBedType>, JsValue> {
    let Some(value) = value else {
        return Ok(None);
    };
    serde_json::from_value::<ProjectBedType>(Value::String(value))
        .map(Some)
        .map_err(|error| JsValue::from_str(&format!("unknown bed type: {error}")))
}

fn print_sequence(value: Option<String>) -> Result<Option<ProcessPrintSequence>, JsValue> {
    let Some(value) = value else {
        return Ok(None);
    };
    match value.as_str() {
        "by layer" => Ok(Some(ProcessPrintSequence::ByLayer)),
        "by object" => Ok(Some(ProcessPrintSequence::ByObject)),
        _ => Err(JsValue::from_str(&format!(
            "unknown print sequence: {value}"
        ))),
    }
}

#[wasm_bindgen]
impl PlaterSession {
    /// Writes the plate's own `bed_type` and `print_sequence`; `null`/`undefined` erases the key.
    /// Returns `{changed, layout}`: `changed` is whether either REAL value changed.
    #[wasm_bindgen(js_name = setPlatePrintSettings)]
    pub fn set_plate_print_settings(
        &mut self,
        plate: usize,
        bed_type_value: Option<String>,
        sequence: Option<String>,
    ) -> Result<String, JsValue> {
        let bed_type = bed_type(bed_type_value)?;
        let sequence = print_sequence(sequence)?;
        let changed = self
            .session
            .set_plate_print_settings(plate, bed_type, sequence)
            .map_err(js_error)?;
        let layout: Value = serde_json::from_str(&self.layout()?)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        Ok(json!({ "changed": changed, "layout": layout }).to_string())
    }
}
