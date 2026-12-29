//! Height range edits (`GUI_ObjectList.cpp` layers editing) at the wasm boundary.

use serde::Serialize;
use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};
use ares_core::{LayerConfigRange, LayerRangeBoundSide, SliceError};

/// `LayerRangeEditor::get_value` (GUI_ObjectLayers.cpp:454-475).
#[wasm_bindgen(js_name = parseLayerRangeBound)]
pub fn parse_layer_range_bound(text: &str) -> Result<f64, JsValue> {
    ares_core::parse_layer_range_bound(text).map_err(js_error)
}

/// One height range in the scene and layout JSON (`Metadata/layer_config_ranges.xml`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LayerRangeJson {
    pub(crate) min_z: f64,
    pub(crate) max_z: f64,
    pub(crate) options: std::collections::BTreeMap<String, String>,
}

impl LayerRangeJson {
    pub(crate) fn from_range(range: &LayerConfigRange) -> Result<Self, SliceError> {
        Ok(Self {
            min_z: range.min_z(),
            max_z: range.max_z(),
            options: range.option_tokens()?,
        })
    }
}

pub(crate) fn ranges_json(ranges: &[LayerConfigRange]) -> Result<Vec<LayerRangeJson>, SliceError> {
    ranges.iter().map(LayerRangeJson::from_range).collect()
}

fn parse_range_json(json: &str) -> Result<(f64, f64), JsValue> {
    let pair: [f64; 2] = serde_json::from_str(json)
        .map_err(|error| JsValue::from_str(&format!("invalid height range: {error}")))?;
    Ok((pair[0], pair[1]))
}

fn parse_ranges(ranges_json: Option<String>) -> Result<Option<Vec<(f64, f64)>>, JsValue> {
    let Some(json) = ranges_json else {
        return Ok(None);
    };
    let pairs: Vec<[f64; 2]> = serde_json::from_str(&json)
        .map_err(|error| JsValue::from_str(&format!("invalid height ranges: {error}")))?;
    Ok(Some(
        pairs.into_iter().map(|pair| (pair[0], pair[1])).collect(),
    ))
}

/// `GUI_ObjectLayers.cpp:110-158` bounds rule: `(range, side, value) -> new range` or nothing.
#[wasm_bindgen(js_name = layerRangeBoundEdit)]
pub fn layer_range_bound_edit(
    old_min: f64,
    old_max: f64,
    side: &str,
    value: f64,
) -> Result<Option<String>, JsValue> {
    let side = match side {
        "min" => LayerRangeBoundSide::Min,
        "max" => LayerRangeBoundSide::Max,
        other => return Err(JsValue::from_str(&format!("unknown range side {other}"))),
    };
    Ok(
        ares_core::edit_layer_range_bound((old_min, old_max), side, value)
            .map(|(min, max)| format!("[{min},{max}]")),
    )
}

#[wasm_bindgen]
impl PlaterSession {
    /// `ObjectList::layers_editing`: inserts the first `{0, 2}` range when there is none.
    #[wasm_bindgen(js_name = layersEditing)]
    pub fn layers_editing(&mut self, object: usize) -> Result<bool, JsValue> {
        self.session.layers_editing(object).map_err(js_error)
    }

    /// `ObjectList::edit_layer_range(range, new_range, dont_update_ui)`.
    #[wasm_bindgen(js_name = editLayerRangeBounds)]
    pub fn edit_layer_range_bounds(
        &mut self,
        object: usize,
        old_range: String,
        new_range: String,
    ) -> Result<bool, JsValue> {
        let old = parse_range_json(&old_range)?;
        let new = parse_range_json(&new_range)?;
        self.session
            .edit_layer_range_bounds(object, old, new)
            .map_err(js_error)
    }

    /// `ObjectList::can_add_new_range_after_current`: whether adding would change the ranges.
    #[wasm_bindgen(js_name = canAddLayerRangeAfterCurrent)]
    pub fn can_add_layer_range_after_current(
        &self,
        object: usize,
        min_z: f64,
        max_z: f64,
    ) -> Result<bool, JsValue> {
        self.session
            .can_add_layer_range_after_current(object, (min_z, max_z))
            .map_err(js_error)
    }

    /// `ObjectList::add_layer_range_after_current`.
    #[wasm_bindgen(js_name = addLayerRangeAfterCurrent)]
    pub fn add_layer_range_after_current(
        &mut self,
        object: usize,
        min_z: f64,
        max_z: f64,
    ) -> Result<bool, JsValue> {
        self.session
            .add_layer_range_after_current(object, (min_z, max_z))
            .map_err(js_error)
    }

    /// `ObjectList::del_layer_range`.
    #[wasm_bindgen(js_name = deleteLayerRange)]
    pub fn delete_layer_range(
        &mut self,
        object: usize,
        min_z: f64,
        max_z: f64,
    ) -> Result<bool, JsValue> {
        self.session
            .delete_layer_range(object, (min_z, max_z))
            .map_err(js_error)
    }

    /// `ObjectList::del_layers_from_object`.
    #[wasm_bindgen(js_name = deleteAllLayerRanges)]
    pub fn delete_all_layer_ranges(&mut self, object: usize) -> Result<bool, JsValue> {
        self.session
            .delete_all_layer_ranges(object)
            .map_err(js_error)
    }

    /// `TabPrintModel::on_value_change` for one range option; `value` absent reverts it.
    #[wasm_bindgen(js_name = setLayerRangeOption)]
    pub fn set_layer_range_option(
        &mut self,
        object: usize,
        range: String,
        key: &str,
        value: Option<String>,
    ) -> Result<(), JsValue> {
        let range = parse_range_json(&range)?;
        self.session
            .set_layer_range_option(object, range, key, value.as_deref())
            .map_err(js_error)
    }

    /// `TabPrintModel::reset_model_config` for one range.
    #[wasm_bindgen(js_name = resetLayerRangeOptions)]
    pub fn reset_layer_range_options(
        &mut self,
        object: usize,
        min_z: f64,
        max_z: f64,
    ) -> Result<(), JsValue> {
        self.session
            .reset_layer_range_options(object, (min_z, max_z))
            .map_err(js_error)
    }

    /// `ObjectList::copy_layers_to_clipboard`: absent ranges copies all (the Layers root).
    #[wasm_bindgen(js_name = copyLayerRanges)]
    pub fn copy_layer_ranges(
        &mut self,
        object: usize,
        ranges_json: Option<String>,
    ) -> Result<(), JsValue> {
        let ranges = parse_ranges(ranges_json)?;
        self.session
            .copy_layer_ranges(object, ranges.as_deref())
            .map_err(js_error)
    }

    /// `ObjectList::paste_layers_into_list`.
    #[wasm_bindgen(js_name = pasteLayerRanges)]
    pub fn paste_layer_ranges(&mut self, object: usize) -> Result<bool, JsValue> {
        self.session.paste_layer_ranges(object).map_err(js_error)
    }
}
