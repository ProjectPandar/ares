//! Colour decomposition recipes for the Import Model auto-mix and Decompose
//! Color actions (`ColorDecomposeRecipe.cpp`).

use ares_core::{
    ColorDecomposeMode, ColorDecomposePhysicalFilament, color_decompose_hex_to_rgb,
    lookup_standard_recipe, recommend_from_physical_filaments,
};
use wasm_bindgen::prelude::*;

fn parse_target(target_hex: &str) -> Result<ares_core::ColorDecomposeRgb, JsValue> {
    color_decompose_hex_to_rgb(target_hex).ok_or_else(|| JsValue::from_str("invalid colour hex"))
}

fn parse_mode(mode: &str) -> ColorDecomposeMode {
    match mode {
        "RYBW" => ColorDecomposeMode::Rybw,
        "CMYW" => ColorDecomposeMode::Cmyw,
        _ => ColorDecomposeMode::MaterialList,
    }
}

#[wasm_bindgen(js_name = colorDecomposeRecipe)]
pub fn color_decompose_recipe(
    target_hex: &str,
    mode: &str,
    preferred_material: &str,
) -> Result<String, JsValue> {
    let target = parse_target(target_hex)?;
    let result = lookup_standard_recipe(target, parse_mode(mode), preferred_material);
    serde_json::to_string(&result).map_err(|error| JsValue::from_str(&error.to_string()))
}

#[wasm_bindgen(js_name = colorDecomposeRecommend)]
pub fn color_decompose_recommend(
    target_hex: &str,
    filaments_json: &str,
    preferred_material: &str,
) -> Result<String, JsValue> {
    let target = parse_target(target_hex)?;
    let filaments: Vec<ColorDecomposePhysicalFilament> = serde_json::from_str(filaments_json)
        .map_err(|error| JsValue::from_str(&error.to_string()))?;
    let result = recommend_from_physical_filaments(target, &filaments, preferred_material);
    serde_json::to_string(&result).map_err(|error| JsValue::from_str(&error.to_string()))
}
