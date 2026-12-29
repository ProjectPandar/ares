//! The object tab, part tab and height range tab key scopes (`TabPrintModel::has_key`).

use serde::Serialize;
use wasm_bindgen::prelude::*;

#[derive(Serialize)]
struct OptionScopes {
    object: Vec<&'static str>,
    part: Vec<&'static str>,
    #[serde(rename = "heightRange")]
    height_range: Vec<&'static str>,
}

fn keys(accepts: impl Fn(&str) -> bool) -> Vec<&'static str> {
    ares_core::option_definitions()
        .iter()
        .map(|definition| definition.key)
        .filter(|key| accepts(key))
        .collect()
}

#[wasm_bindgen(js_name = optionScopes)]
pub fn option_scopes() -> Result<String, JsValue> {
    let scopes = OptionScopes {
        object: keys(ares_core::object_accepts),
        part: keys(ares_core::part_accepts),
        height_range: keys(ares_core::layer_range_accepts),
    };
    serde_json::to_string(&scopes).map_err(|error| JsValue::from_str(&error.to_string()))
}
