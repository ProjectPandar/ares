use ares_core::{
    GuiProfileSliceRequest, HeightProfileSmoothingParams, LayerHeightEditAction,
    LayerHeightEditStamp, LayerHeightProfileEdit, ProfileSliceRequest,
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
    Adaptive {
        quality: f32,
    },
    Smooth {
        radius: u32,
        keep_min: bool,
    },
    Reset,
    BrushStart,
    BrushStamp {
        action: BrushAction,
        z: f64,
        band_width: f64,
    },
    BrushAccept,
    BrushDiscard,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum BrushAction {
    Increase,
    Decrease,
    Reduce,
    Smooth,
}

impl Edit {
    fn parse(json: &str) -> Result<LayerHeightProfileEdit, JsValue> {
        Ok(match serde_json::from_str(json).map_err(js_error)? {
            Self::Adaptive { quality } => LayerHeightProfileEdit::Adaptive { quality },
            Self::Smooth { radius, keep_min } => {
                LayerHeightProfileEdit::Smooth(HeightProfileSmoothingParams { radius, keep_min })
            }
            Self::Reset => LayerHeightProfileEdit::Reset,
            Self::BrushStart => LayerHeightProfileEdit::BrushStart,
            Self::BrushAccept => LayerHeightProfileEdit::BrushAccept,
            Self::BrushDiscard => LayerHeightProfileEdit::BrushDiscard,
            Self::BrushStamp {
                action,
                z,
                band_width,
            } => LayerHeightProfileEdit::BrushStamp(LayerHeightEditStamp {
                action: match action {
                    BrushAction::Increase => LayerHeightEditAction::Increase,
                    BrushAction::Decrease => LayerHeightEditAction::Decrease,
                    BrushAction::Reduce => LayerHeightEditAction::Reduce,
                    BrushAction::Smooth => LayerHeightEditAction::Smooth,
                },
                z,
                band_width,
                delta: f64::from(0.005_f32),
            }),
        })
    }
}

#[wasm_bindgen]
impl PlaterSession {
    /// The draft texture header (cell count and the dimensions of each level), then both RGBA levels.
    #[wasm_bindgen(js_name = layerHeightBrushTexture)]
    pub fn layer_height_brush_texture(&self, object: usize) -> Result<Vec<u8>, JsValue> {
        let texture = self
            .session
            .layer_height_brush_texture(object)
            .map_err(js_error)?;
        let [detail, plain] = texture.levels;
        let mut bytes = Vec::with_capacity(20 + detail.rgba.len() + plain.rgba.len());
        for field in [
            texture.cells,
            detail.width,
            detail.height,
            plain.width,
            plain.height,
        ] {
            bytes.extend((field as u32).to_le_bytes());
        }
        bytes.extend(detail.rgba);
        bytes.extend(plain.rgba);
        Ok(bytes)
    }

    /// Edits the selected object's profile using the loaded project's presets.
    #[wasm_bindgen(js_name = editLayerHeightProfile)]
    pub fn edit_layer_height_profile(
        &mut self,
        object: usize,
        edit_json: &str,
        overrides_json: &str,
    ) -> Result<js_sys::Object, JsValue> {
        let overrides = crate::parse_overrides(Some(overrides_json)).map_err(js_error)?;
        let edit = Edit::parse(edit_json)?;
        let (profile, has_variable_layer) = {
            let result = self
                .session
                .edit_layer_height_profile(object, edit, &overrides)
                .map_err(js_error)?;
            (result.profile.to_vec(), result.has_variable_layer)
        };
        self.brush_result(edit, profile, has_variable_layer)
    }

    /// Edits the selected object's profile with the same preset options as slicing.
    #[wasm_bindgen(js_name = editLayerHeightProfileWithProfiles)]
    pub fn edit_layer_height_profile_with_profiles(
        &mut self,
        object: usize,
        edit_json: &str,
        catalog: &PresetCatalog,
        request_json: &str,
    ) -> Result<js_sys::Object, JsValue> {
        let (selection, options): (String, String) =
            serde_json::from_str(request_json).map_err(js_error)?;
        let options = ProfileSliceOptions::parse(&options).map_err(js_error)?;
        let overrides = options.overrides();
        let edit = Edit::parse(edit_json)?;
        let (profile, has_variable_layer) = {
            let result = self
                .session
                .edit_layer_height_profile_with_profiles(
                    object,
                    edit,
                    GuiProfileSliceRequest(ProfileSliceRequest {
                        filename: &self.filename,
                        catalog_json: catalog.catalog_json(),
                        selection_json: &selection,
                        plate: None,
                        overrides: &overrides,
                        placement: ares_core::Placement::None,
                    }),
                )
                .map_err(js_error)?;
            (result.profile.to_vec(), result.has_variable_layer)
        };
        self.brush_result(edit, profile, has_variable_layer)
    }
}

impl PlaterSession {
    fn brush_result(
        &self,
        edit: LayerHeightProfileEdit,
        profile: Vec<f64>,
        has_variable_layer: bool,
    ) -> Result<js_sys::Object, JsValue> {
        let view = if matches!(edit, LayerHeightProfileEdit::BrushStart) {
            let mut view = Vec::with_capacity(profile.len() + 4);
            view.extend(self.session.layer_height_brush_dimensions().unwrap());
            let fixed = self.session.layer_height_brush_is_fixed().unwrap();
            view.push(if fixed { 1.0 } else { 0.0 });
            view.extend(profile);
            view
        } else {
            profile
        };
        let object = js_sys::Object::new();
        let array = js_sys::Float64Array::from(view.as_slice());
        js_sys::Reflect::set(&object, &JsValue::from_str("profile"), &array)?;
        js_sys::Reflect::set(
            &object,
            &JsValue::from_str("hasVariableLayer"),
            &JsValue::from_bool(has_variable_layer),
        )?;
        Ok(object)
    }
}
