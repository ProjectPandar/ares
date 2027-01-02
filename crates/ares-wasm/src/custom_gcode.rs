//! Custom G-code placeholder and reserved-tag bindings (`EditGCodeDialog.cpp`).
use wasm_bindgen::prelude::*;

use crate::plater::js_error;

#[wasm_bindgen(js_name = customGcodePlaceholders)]
pub fn custom_gcode_placeholders(key: &str) -> Result<String, JsValue> {
    serde_json::to_string(&ares_core::custom_gcode_placeholders(key)).map_err(js_error)
}

#[wasm_bindgen(js_name = customGcodeOptionPlaceholders)]
pub fn custom_gcode_option_placeholders(keys_json: &str) -> Result<String, JsValue> {
    let keys: Vec<String> = serde_json::from_str(keys_json).map_err(js_error)?;
    let refs: Vec<&str> = keys.iter().map(String::as_str).collect();
    serde_json::to_string(&ares_core::custom_gcode_option_placeholders(&refs)).map_err(js_error)
}

#[wasm_bindgen(js_name = customGcodePresetOptionKeys)]
pub fn custom_gcode_preset_option_keys(kind: &str) -> Result<String, JsValue> {
    serde_json::to_string(&ares_core::custom_gcode_preset_option_keys(kind)).map_err(js_error)
}

#[wasm_bindgen(js_name = customGcodeFullConfigDefaultKeys)]
pub fn custom_gcode_full_config_default_keys() -> Result<String, JsValue> {
    serde_json::to_string(&ares_core::custom_gcode_full_config_default_keys()).map_err(js_error)
}

#[wasm_bindgen(js_name = insertCustomGcodePlaceholder)]
pub fn insert_custom_gcode_placeholder(
    text: &str,
    cursor_utf16: usize,
    value: &str,
) -> Result<String, JsValue> {
    serde_json::to_string(&ares_core::insert_custom_gcode_placeholder(
        text,
        cursor_utf16,
        value,
    ))
    .map_err(js_error)
}

#[wasm_bindgen(js_name = customGcodeWarning)]
pub fn custom_gcode_warning(title: &str, gcode: &str, is_bbl: bool) -> Result<JsValue, JsValue> {
    let tags = ares_core::contains_reserved_tags(gcode, 5, is_bbl);
    match ares_core::reserved_keyword_message(title, &tags) {
        Some(message) => Ok(JsValue::from_str(
            &serde_json::to_string(&message).map_err(js_error)?,
        )),
        None => Ok(JsValue::NULL),
    }
}
