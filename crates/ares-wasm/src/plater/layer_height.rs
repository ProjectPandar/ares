use ares_core::{
    GuiProfileSliceRequest, HeightProfileSmoothingParams, LayerHeightProfileEdit,
    ProfileSliceRequest,
};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

use super::{PlaterSession, PresetCatalog, ProfileSliceOptions, js_error};

#[derive(Deserialize)]
#[serde(
    tag = "op",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum Edit {
    Adaptive { quality: f32 },
    Smooth { radius: u32, keep_min: bool },
    Reset,
}

impl Edit {
    fn parse(json: &str) -> Result<LayerHeightProfileEdit, JsValue> {
        Ok(match serde_json::from_str(json).map_err(js_error)? {
            Self::Adaptive { quality } => LayerHeightProfileEdit::Adaptive { quality },
            Self::Smooth { radius, keep_min } => {
                LayerHeightProfileEdit::Smooth(HeightProfileSmoothingParams { radius, keep_min })
            }
            Self::Reset => LayerHeightProfileEdit::Reset,
        })
    }
}

#[wasm_bindgen]
impl PlaterSession {
    /// Edits the selected object's profile using the loaded project's presets.
    #[wasm_bindgen(js_name = editLayerHeightProfile)]
    pub fn edit_layer_height_profile(
        &mut self,
        object: usize,
        edit_json: &str,
        overrides_json: &str,
    ) -> Result<Vec<f64>, JsValue> {
        let overrides = crate::parse_overrides(Some(overrides_json)).map_err(js_error)?;
        self.session
            .edit_layer_height_profile(object, Edit::parse(edit_json)?, &overrides)
            .map(<[f64]>::to_vec)
            .map_err(js_error)
    }

    /// Edits the selected object's profile with the same preset options as slicing.
    #[wasm_bindgen(js_name = editLayerHeightProfileWithProfiles)]
    pub fn edit_layer_height_profile_with_profiles(
        &mut self,
        object: usize,
        edit_json: &str,
        catalog: &PresetCatalog,
        request_json: &str,
    ) -> Result<Vec<f64>, JsValue> {
        let (selection, options): (String, String) =
            serde_json::from_str(request_json).map_err(js_error)?;
        let options = ProfileSliceOptions::parse(&options).map_err(js_error)?;
        let overrides = options.overrides();
        self.session
            .edit_layer_height_profile_with_profiles(
                object,
                Edit::parse(edit_json)?,
                GuiProfileSliceRequest(ProfileSliceRequest {
                    filename: &self.filename,
                    catalog_json: catalog.catalog_json(),
                    selection_json: &selection,
                    plate: None,
                    overrides: &overrides,
                    placement: ares_core::Placement::None,
                }),
            )
            .map(<[f64]>::to_vec)
            .map_err(js_error)
    }
}
