//! Text emboss volume bindings (`EmbossJob.cpp:294-415,1063-1200`).

use wasm_bindgen::prelude::*;

use ares_core::ProjectVolumeType;
use ares_core::plater::TextVolumeSettings;

use super::{PlaterSession, js_error};

fn settings(json: &str) -> Result<TextVolumeSettings, JsValue> {
    serde_json::from_str(json).map_err(js_error)
}

fn volume_type(name: &str) -> Result<ProjectVolumeType, JsValue> {
    match name {
        "ModelPart" => Ok(ProjectVolumeType::ModelPart),
        "NegativeVolume" => Ok(ProjectVolumeType::NegativeVolume),
        "ParameterModifier" => Ok(ProjectVolumeType::ParameterModifier),
        _ => Err(js_error(format!("unknown text volume type {name}"))),
    }
}

#[wasm_bindgen]
impl PlaterSession {
    #[wasm_bindgen(js_name = registerTextFont)]
    pub fn register_text_font(&mut self, path: &str, data: Vec<u8>) -> Result<(), JsValue> {
        self.session
            .register_text_font(path, &data)
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = addTextObject)]
    pub fn add_text_object(
        &mut self,
        settings_json: &str,
        bed_x: Option<f64>,
        bed_y: Option<f64>,
    ) -> Result<u32, JsValue> {
        let bed = match (bed_x, bed_y) {
            (Some(x), Some(y)) => Some([x, y]),
            _ => None,
        };
        self.session
            .add_text_object(&settings(settings_json)?, bed)
            .map(|index| index as u32)
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = addTextVolume)]
    pub fn add_text_volume(
        &mut self,
        object: usize,
        volume_type_name: &str,
        settings_json: &str,
        transform: Option<String>,
    ) -> Result<u32, JsValue> {
        let transform = transform
            .as_deref()
            .map(ares_core::Transform3d::parse_3mf)
            .transpose()
            .map_err(js_error)?;
        self.session
            .add_text_volume(
                object,
                volume_type(volume_type_name)?,
                &settings(settings_json)?,
                transform,
            )
            .map(|index| index as u32)
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = updateTextVolume)]
    pub fn update_text_volume(
        &mut self,
        object: usize,
        volume: usize,
        settings_json: &str,
    ) -> Result<bool, JsValue> {
        self.session
            .update_text_volume(object, volume, &settings(settings_json)?)
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = setTextVolumeFromSurface)]
    pub fn set_text_volume_from_surface(
        &mut self,
        object: usize,
        volume: usize,
        distance: Option<f32>,
        previous: Option<f32>,
    ) -> Result<(), JsValue> {
        self.session
            .set_text_volume_from_surface(object, volume, distance, previous)
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = closeTextVolume)]
    pub fn close_text_volume(
        &mut self,
        object: usize,
        volume: usize,
        text: &str,
    ) -> Result<bool, JsValue> {
        self.session
            .close_text_volume(object, volume, text)
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = setTextVolumeType)]
    pub fn set_text_volume_type(
        &mut self,
        object: usize,
        volume: usize,
        type_name: &str,
    ) -> Result<u32, JsValue> {
        self.session
            .set_text_volume_type(object, volume, volume_type(type_name)?)
            .map(|index| index as u32)
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = textFontMetadata)]
    pub fn text_font_metadata(&self, path: &str, collection: u32) -> Result<String, JsValue> {
        let metadata = self
            .session
            .text_font_metadata(path, collection)
            .map_err(js_error)?;
        serde_json::to_string(&metadata).map_err(js_error)
    }

    #[wasm_bindgen(js_name = textFontMissingGlyphs)]
    pub fn text_font_missing_glyphs(
        &self,
        path: &str,
        collection: u32,
        text: &str,
    ) -> Result<String, JsValue> {
        self.session
            .text_font_missing_glyphs(path, collection, text)
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = textVolumeSettings)]
    pub fn text_volume_settings(
        &self,
        object: usize,
        volume: usize,
    ) -> Result<Option<String>, JsValue> {
        match self
            .session
            .text_volume_settings(object, volume)
            .map_err(js_error)?
        {
            Some(settings) => serde_json::to_string(&settings).map(Some).map_err(js_error),
            None => Ok(None),
        }
    }
}
