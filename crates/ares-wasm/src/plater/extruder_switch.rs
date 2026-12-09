use ares_core::ProcessExtruderSwitch;
use wasm_bindgen::prelude::*;

use super::js_error;

/// The print tab's extruder switch for the printer, project and process options it reads.
#[wasm_bindgen(js_name = processExtruderSwitch)]
pub fn process_extruder_switch(input: &str) -> Result<String, JsValue> {
    let switch = ProcessExtruderSwitch::from_json(input).map_err(js_error)?;
    serde_json::to_string(&switch).map_err(js_error)
}
