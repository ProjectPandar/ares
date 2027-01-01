use super::{PlaterSession, js_error};
use ares_core::texture_displacement::{
    TextureDisplacementLayer, TextureDisplacementOptions, layer_color_texture_rgba,
    layer_height_texture_rgba,
};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
struct TextureMeta {
    name: String,
    path: String,
}

#[derive(Serialize)]
struct PreviewPartJson<'a> {
    volume: u32,
    vertices: &'a [[f32; 3]],
    indices: &'a [[u32; 3]],
    colors: &'a [u8],
}

#[derive(Serialize)]
struct PreviewJson<'a> {
    canceled: bool,
    palette: &'a [[f32; 3]],
    parts: Vec<PreviewPartJson<'a>>,
}

#[derive(Serialize)]
struct TextureState<'a> {
    version: u32,
    options: &'a TextureDisplacementOptions,
    layers: &'a [TextureDisplacementLayer],
}

#[wasm_bindgen]
impl PlaterSession {
    /// The stored texture-displacement layers and options JSON, without picture bytes.
    #[wasm_bindgen(js_name = textureDisplacement)]
    pub fn texture_displacement(&self, object: u32) -> Result<String, JsValue> {
        let (layers, options) = self
            .session
            .texture_layers_and_options(object)
            .map_err(js_error)?;
        serde_json::to_string(&TextureState {
            version: 1,
            options: &options,
            layers: &layers,
        })
        .map_err(js_error)
    }

    /// The picture bytes of layer `slot`, if it has one.
    #[wasm_bindgen(js_name = texturePicture)]
    pub fn texture_picture(&self, object: u32, slot: i32) -> Result<Option<Vec<u8>>, JsValue> {
        let (layers, _) = self
            .session
            .texture_layers_and_options(object)
            .map_err(js_error)?;
        Ok(layers
            .into_iter()
            .find(|layer| layer.slot == slot)
            .and_then(|layer| layer.image_data))
    }

    #[wasm_bindgen(js_name = addTextureLayer)]
    pub fn add_texture_layer(
        &mut self,
        object: u32,
        name: Option<String>,
        path: Option<String>,
        image_data: Option<Vec<u8>>,
    ) -> Result<(), JsValue> {
        let texture = name
            .zip(path)
            .zip(image_data)
            .map(
                |((name, path), image_data)| ares_core::TextureLibraryEntry {
                    name,
                    path,
                    image_data,
                },
            );
        self.session
            .add_texture_layer(object, texture)
            .map(|_| ())
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = setTextureLayerTexture)]
    pub fn set_texture_layer_texture(
        &mut self,
        object: u32,
        slot: i32,
        meta_json: &str,
        image_data: Vec<u8>,
    ) -> Result<(), JsValue> {
        let TextureMeta { name, path } = serde_json::from_str(meta_json).map_err(js_error)?;
        self.session
            .set_layer_texture(
                object,
                slot,
                ares_core::TextureLibraryEntry {
                    name,
                    path,
                    image_data,
                },
            )
            .map(|_| ())
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = importCustomTexture)]
    pub fn import_custom_texture(
        &mut self,
        object: u32,
        slot: i32,
        meta_json: &str,
        image_data: Vec<u8>,
    ) -> Result<(), JsValue> {
        let TextureMeta { name, path } = serde_json::from_str(meta_json).map_err(js_error)?;
        self.session
            .import_custom_texture(object, slot, (name, path, image_data))
            .map(|_| ())
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = removeTextureLayer)]
    pub fn remove_texture_layer(&mut self, object: u32, slot: i32) -> Result<(), JsValue> {
        self.session
            .remove_texture_layer(object, slot)
            .map(|_| ())
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = moveTextureLayer)]
    pub fn move_texture_layer(
        &mut self,
        object: u32,
        slot: i32,
        to_index: i32,
    ) -> Result<(), JsValue> {
        self.session
            .move_texture_layer(object, slot, to_index)
            .map(|_| ())
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = setTextureLayerSettings)]
    pub fn set_texture_layer_settings(
        &mut self,
        object: u32,
        layer_json: &str,
    ) -> Result<(), JsValue> {
        let mut layer: TextureDisplacementLayer =
            serde_json::from_str(layer_json).map_err(js_error)?;
        if layer.image_data.is_none() {
            let (layers, _) = self
                .session
                .texture_layers_and_options(object)
                .map_err(js_error)?;
            if let Some(existing) = layers.into_iter().find(|item| item.slot == layer.slot) {
                layer.image_data = existing.image_data;
            }
        }
        self.session
            .set_texture_layer_settings(object, layer)
            .map(|_| ())
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = setTextureOptions)]
    pub fn set_texture_options(&mut self, object: u32, options_json: &str) -> Result<(), JsValue> {
        let options: TextureDisplacementOptions =
            serde_json::from_str(options_json).map_err(js_error)?;
        self.session
            .set_texture_options(object, options)
            .map(|_| ())
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = selectWholeModelTexture)]
    pub fn select_whole_model_texture(&mut self, object: u32, slot: u8) -> Result<(), JsValue> {
        self.session
            .select_whole_model_texture(object, slot)
            .map(|_| ())
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = eraseWholeModelTexture)]
    pub fn erase_whole_model_texture(&mut self, object: u32, slot: u8) -> Result<(), JsValue> {
        self.session
            .erase_whole_model_texture(object, slot)
            .map(|_| ())
            .map_err(js_error)
    }

    /// The Normal preview: the displaced meshes of every painted part, never written back to the project.
    /// `cancel` is an `Int32Array` over a shared buffer; nonzero stops the run and returns `canceled`.
    #[wasm_bindgen(js_name = previewTextureDisplacement)]
    pub fn preview_texture_displacement(
        &self,
        object: u32,
        cancel: Option<js_sys::Int32Array>,
    ) -> Result<String, JsValue> {
        let mut callback = |_: i32| -> bool {
            match &cancel {
                Some(flag) => js_sys::Atomics::load::<js_sys::Int32Array>(flag, 0)
                    .map_or(true, |value| value == 0),
                None => true,
            }
        };
        let outcome = self
            .session
            .preview_texture_displacement(object, Some(&mut callback))
            .map_err(js_error)?;
        let parts = outcome
            .parts
            .iter()
            .map(|part| PreviewPartJson {
                volume: part.volume_id,
                vertices: &part.vertices,
                indices: &part.indices,
                colors: &part.triangle_color,
            })
            .collect();
        serde_json::to_string(&PreviewJson {
            canceled: outcome.canceled,
            palette: &outcome.palette,
            parts,
        })
        .map_err(js_error)
    }

    /// The active layer's height image for the Fast shader, box-filtered to at most 2048 px:
    /// `[width u32 LE, height u32 LE, RGBA bytes]`.
    #[wasm_bindgen(js_name = textureLayerHeight)]
    pub fn texture_layer_height(&self, object: u32, slot: i32) -> Result<Vec<u8>, JsValue> {
        let (layers, _) = self
            .session
            .texture_layers_and_options(object)
            .map_err(js_error)?;
        let layer = layers
            .into_iter()
            .find(|layer| layer.slot == slot)
            .ok_or_else(|| js_error("No such texture layer"))?;
        let Some((width, height, rgba)) = layer_height_texture_rgba(&layer, 2048) else {
            return Ok(Vec::new());
        };
        let mut out = Vec::with_capacity(8 + rgba.len());
        out.extend_from_slice(&(width as u32).to_le_bytes());
        out.extend_from_slice(&(height as u32).to_le_bytes());
        out.extend_from_slice(&rgba);
        Ok(out)
    }

    /// The active layer's colour image for the Fast shader, `[width, height, RGBA]`; empty when grey.
    #[wasm_bindgen(js_name = textureLayerColor)]
    pub fn texture_layer_color(&self, object: u32, slot: i32) -> Result<Vec<u8>, JsValue> {
        let (layers, _) = self
            .session
            .texture_layers_and_options(object)
            .map_err(js_error)?;
        let layer = layers
            .into_iter()
            .find(|layer| layer.slot == slot)
            .ok_or_else(|| js_error("No such texture layer"))?;
        let Some((width, height, rgba)) = layer_color_texture_rgba(&layer, 2048) else {
            return Ok(Vec::new());
        };
        let mut out = Vec::with_capacity(8 + rgba.len());
        out.extend_from_slice(&(width as u32).to_le_bytes());
        out.extend_from_slice(&(height as u32).to_le_bytes());
        out.extend_from_slice(&rgba);
        Ok(out)
    }

    /// The active layer's cylindrical/spherical projection frame: JSON `{mode, center, axis}`.
    #[wasm_bindgen(js_name = textureLayerFrame)]
    pub fn texture_layer_frame(&self, object: u32, slot: i32) -> Result<String, JsValue> {
        let (mode, center, axis) = self
            .session
            .texture_layer_projection_frame(object, slot)
            .map_err(js_error)?;
        Ok(serde_json::json!({ "mode": mode, "center": center, "axis": axis }).to_string())
    }

    /// Bakes every painted part of `object`; `cancel` is an `Int32Array` over a shared buffer
    /// whose element 0, when nonzero, stops the bake without changing the project.
    #[wasm_bindgen(js_name = bakeTextureDisplacement)]
    pub fn bake_texture_displacement(
        &mut self,
        object: u32,
        cancel: Option<js_sys::Int32Array>,
        on_progress: Option<js_sys::Function>,
    ) -> Result<String, JsValue> {
        let mut callback = |percent: i32| -> bool {
            if let Some(callback) = &on_progress {
                let _ = callback.call1(&JsValue::NULL, &JsValue::from(percent));
            }
            match &cancel {
                Some(flag) => js_sys::Atomics::load::<js_sys::Int32Array>(flag, 0)
                    .map_or(true, |value| value == 0),
                None => true,
            }
        };
        let outcome = self
            .session
            .bake_texture_displacement(object, Some(&mut callback))
            .map_err(js_error)?;
        Ok(serde_json::json!({
            "undoName": outcome.undo_name,
            "committedParts": outcome.committed_parts,
            "canceled": outcome.canceled,
            "refined": outcome.refined,
            "budget": outcome.budget,
            "budgetLimited": outcome.budget_limited,
        })
        .to_string())
    }
}
