//! Plate Settings window's bed type and print sequence rows
//! (`Plater.cpp:23296-23334`, `PartPlate.cpp:286-358`).

use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

fn wire<T: serde::de::DeserializeOwned>(
    value: Option<String>,
    name: &str,
) -> Result<Option<T>, JsValue> {
    value
        .map(|value| serde_json::from_value(Value::String(value)))
        .transpose()
        .map_err(|error| JsValue::from_str(&format!("unknown {name}: {error}")))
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
        let bed_type = wire(bed_type_value, "bed type")?;
        let sequence = wire(sequence, "print sequence")?;
        let changed = self
            .session
            .set_plate_print_settings(plate, bed_type, sequence)
            .map_err(js_error)?;
        let layout: Value = serde_json::from_str(&self.layout()?)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        Ok(json!({ "changed": changed, "layout": layout }).to_string())
    }
}
