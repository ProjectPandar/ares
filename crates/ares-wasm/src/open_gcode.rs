use wasm_bindgen::prelude::*;

use crate::SliceOutput;

/// `Plater::load_gcode` (`Plater.cpp:18215-18390`): parses the config block of a
/// `.gcode` file and returns its preview result (`GCodeProcessor::process_file`).
#[wasm_bindgen(js_name = openGcodeProcessed)]
pub fn open_gcode_processed(input: Vec<u8>) -> Result<SliceOutput, JsValue> {
    let text = std::str::from_utf8(&input)
        .map_err(|error| JsValue::from_str(&format!("invalid G-code text: {error}")))?;
    let output = ares_core::open_gcode_preview(text)
        .map_err(|error| JsValue::from_str(&error.to_string()))?;
    Ok(SliceOutput::from_processed(output).with_only_gcode())
}
