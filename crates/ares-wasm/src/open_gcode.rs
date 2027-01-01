use wasm_bindgen::prelude::*;

use crate::SliceOutput;

/// `Plater::load_gcode` (`Plater.cpp:18215-18390`): previews a `.gcode` file
/// (`GCodeProcessor::process_file`), with its config block when the producer writes one.
#[wasm_bindgen(js_name = openGcodeProcessed)]
pub fn open_gcode_processed(input: Vec<u8>, name: String) -> Result<SliceOutput, JsValue> {
    let text = std::str::from_utf8(&input)
        .map_err(|error| JsValue::from_str(&format!("invalid G-code text: {error}")))?;
    let output = ares_core::open_gcode_preview(text, &name)
        .map_err(|error| JsValue::from_str(&error.to_string()))?;
    Ok(SliceOutput::from_processed(output).with_only_gcode())
}
