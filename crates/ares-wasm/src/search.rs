//! Browser bindings for the GUI settings search (`ares-core::search_settings`).

use wasm_bindgen::prelude::*;

pub fn search_settings_text(
    catalog_json: &str,
    query: &str,
    mode: &str,
    kind: &str,
) -> Result<String, String> {
    ares_core::search_settings(catalog_json, query, mode, kind)
}

/// Scored settings search results JSON for the catalog built from PrintConfigDef + layouts.
#[wasm_bindgen(js_name = searchSettings)]
pub fn search_settings(
    catalog_json: &str,
    query: &str,
    mode: &str,
    kind: &str,
) -> Result<String, JsValue> {
    search_settings_text(catalog_json, query, mode, kind).map_err(|error| JsValue::from_str(&error))
}
