//! Height range edits (`GUI_ObjectList.cpp` layers editing) at the wasm boundary.

use serde::Serialize;
use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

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
    pub(crate) fn from_range(range: &ares_core::LayerConfigRange) -> Self {
        Self {
            min_z: range.min_z(),
            max_z: range.max_z(),
            options: range.option_tokens().unwrap_or_default(),
        }
    }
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

#[wasm_bindgen]
impl PlaterSession {
    /// `ObjectList::layers_editing`: inserts the first `{0, 2}` range when there is none.
    #[wasm_bindgen(js_name = layersEditing)]
    pub fn layers_editing(&mut self, object: usize) -> Result<bool, JsValue> {
        self.session.layers_editing(object).map_err(js_error)
    }

    /// `ObjectList::edit_layer_range(range, new_range, dont_update_ui)`.
    #[allow(clippy::too_many_arguments)]
    #[wasm_bindgen(js_name = editLayerRangeBounds)]
    pub fn edit_layer_range_bounds(
        &mut self,
        object: usize,
        old_min: f64,
        old_max: f64,
        new_min: f64,
        new_max: f64,
    ) -> Result<bool, JsValue> {
        self.session
            .edit_layer_range_bounds(object, (old_min, old_max), (new_min, new_max))
            .map_err(js_error)
    }

    /// `ObjectLayers::create_layer` Min Z callback.
    #[wasm_bindgen(js_name = editLayerRangeMin)]
    pub fn edit_layer_range_min(
        &mut self,
        object: usize,
        old_min: f64,
        old_max: f64,
        min_z: f64,
    ) -> Result<bool, JsValue> {
        self.session
            .edit_layer_range_min(object, (old_min, old_max), min_z)
            .map_err(js_error)
    }

    /// `ObjectLayers::create_layer` Max Z callback.
    #[wasm_bindgen(js_name = editLayerRangeMax)]
    pub fn edit_layer_range_max(
        &mut self,
        object: usize,
        old_min: f64,
        old_max: f64,
        max_z: f64,
    ) -> Result<bool, JsValue> {
        self.session
            .edit_layer_range_max(object, (old_min, old_max), max_z)
            .map_err(js_error)
    }

    /// `ObjectList::edit_layer_range(range, layer_height)`.
    #[wasm_bindgen(js_name = editLayerRangeHeight)]
    pub fn edit_layer_range_height(
        &mut self,
        object: usize,
        min_z: f64,
        max_z: f64,
        layer_height: f64,
    ) -> Result<bool, JsValue> {
        self.session
            .edit_layer_range_height(object, (min_z, max_z), layer_height)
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
    #[allow(clippy::too_many_arguments)]
    #[wasm_bindgen(js_name = setLayerRangeOption)]
    pub fn set_layer_range_option(
        &mut self,
        object: usize,
        min_z: f64,
        max_z: f64,
        key: &str,
        value: Option<String>,
    ) -> Result<(), JsValue> {
        self.session
            .set_layer_range_option(object, (min_z, max_z), key, value.as_deref())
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
