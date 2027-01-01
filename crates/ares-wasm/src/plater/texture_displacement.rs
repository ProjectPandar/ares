use super::{PlaterSession, js_error};
use ares_core::TexturePreviewOutcome;
use ares_core::texture_displacement::{
    TextureDisplacementLayer, TextureDisplacementOptions, height_texture_has_color,
    layer_texture_rgba,
};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CaptureRequest {
    instance: usize,
    right: [f32; 3],
    up: [f32; 3],
    set_method: bool,
}

#[derive(Deserialize)]
struct VisibleRequest {
    instance: usize,
    eye: [f64; 3],
    forward: [f64; 3],
    ortho: bool,
}

#[derive(Deserialize)]
struct TextureMeta {
    name: String,
    path: String,
}

#[wasm_bindgen]
pub struct PreviewPartData {
    volume: u32,
    vertices: Vec<f32>,
    indices: Vec<u32>,
    runs: Vec<u32>,
}

#[wasm_bindgen]
impl PreviewPartData {
    #[wasm_bindgen(getter)]
    pub fn volume(&self) -> u32 {
        self.volume
    }

    #[wasm_bindgen(js_name = takeVertices)]
    pub fn take_vertices(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.vertices)
    }

    #[wasm_bindgen(js_name = takeIndices)]
    pub fn take_indices(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.indices)
    }

    /// `(entry, start, count)` triples: triangles of each colour run in the sorted index buffer.
    #[wasm_bindgen(js_name = takeRuns)]
    pub fn take_runs(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.runs)
    }
}

#[wasm_bindgen]
pub struct PreviewOutcomeData {
    canceled: bool,
    palette: Vec<f32>,
    parts: Vec<Option<PreviewPartData>>,
}

impl PreviewOutcomeData {
    fn new(outcome: TexturePreviewOutcome) -> Self {
        Self {
            canceled: outcome.canceled,
            palette: outcome
                .palette
                .iter()
                .flat_map(|entry| entry.iter().copied())
                .collect(),
            parts: outcome
                .parts
                .into_iter()
                .map(|part| {
                    let mut runs = Vec::with_capacity(part.runs.len() * 3);
                    for run in part.runs {
                        runs.extend_from_slice(&[run.entry, run.start, run.count]);
                    }
                    Some(PreviewPartData {
                        volume: part.volume_id,
                        vertices: part.vertices.iter().flatten().copied().collect(),
                        indices: part.indices.iter().flatten().copied().collect(),
                        runs,
                    })
                })
                .collect(),
        }
    }
}

#[wasm_bindgen]
impl PreviewOutcomeData {
    #[wasm_bindgen(getter)]
    pub fn canceled(&self) -> bool {
        self.canceled
    }

    pub fn len(&self) -> u32 {
        self.parts.len() as u32
    }

    #[wasm_bindgen(js_name = takePart)]
    pub fn take_part(&mut self, index: usize) -> Result<PreviewPartData, JsValue> {
        self.parts
            .get_mut(index)
            .and_then(Option::take)
            .ok_or_else(|| js_error("Preview part index out of range"))
    }

    #[wasm_bindgen(js_name = takePalette)]
    pub fn take_palette(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.palette)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TextureState<'a> {
    version: u32,
    options: &'a TextureDisplacementOptions,
    layers: &'a [TextureDisplacementLayer],
    has_color: Vec<bool>,
    image_crc32: Vec<u32>,
}

#[derive(Serialize)]
struct FastPaletteEntry {
    rgb: [f32; 3],
    lab: [f32; 3],
    a: i32,
    b: i32,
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
        let has_color = layers
            .iter()
            .map(|layer| height_texture_has_color(layer))
            .collect();
        let image_crc32 = layers
            .iter()
            .map(|layer| layer.image_data.as_ref().map_or(0, |image| image.crc32()))
            .collect();
        serde_json::to_string(&TextureState {
            version: 1,
            options: &options,
            layers: &layers,
            has_color,
            image_crc32,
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
            .and_then(|layer| layer.image_data)
            .map(|image| image.bytes().to_vec()))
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

    #[wasm_bindgen(js_name = captureTextureViewProjection)]
    pub fn capture_texture_view_projection(
        &mut self,
        object: u32,
        slot: i32,
        request_json: &str,
    ) -> Result<(), JsValue> {
        let request: CaptureRequest = serde_json::from_str(request_json).map_err(js_error)?;
        let target = ares_core::TextureTarget {
            object,
            instance: request.instance,
            slot: slot.try_into().map_err(js_error)?,
        };
        self.session
            .capture_texture_view_projection(target, request.right, request.up, request.set_method)
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = selectTextureVisibleFaces)]
    pub fn select_texture_visible_faces(
        &mut self,
        object: u32,
        slot: u8,
        request_json: &str,
    ) -> Result<(), JsValue> {
        let request: VisibleRequest = serde_json::from_str(request_json).map_err(js_error)?;
        let target = ares_core::TextureTarget {
            object,
            instance: request.instance,
            slot,
        };
        let view = ares_core::TextureView {
            eye: request.eye,
            forward: request.forward,
            ortho: request.ortho,
        };
        self.session
            .select_texture_visible_faces(target, view)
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

    /// The Normal preview: the displaced meshes of every painted part, returned as typed arrays
    /// (vertices, indices sorted by palette entry, `(entry, start, count)` runs and the palette).
    /// `cancel` is an `Int32Array` over a shared buffer; nonzero stops the run and returns `canceled`.
    #[wasm_bindgen(js_name = previewTextureDisplacement)]
    pub fn preview_texture_displacement(
        &self,
        object: u32,
        cancel: Option<js_sys::Int32Array>,
    ) -> Result<PreviewOutcomeData, JsValue> {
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
        Ok(PreviewOutcomeData::new(outcome))
    }

    /// The Fast shader's printable palette and flat-colour flag: JSON `{entries:[{rgb,a,b}], pureOnly}`.
    #[wasm_bindgen(js_name = textureFastPalette)]
    pub fn texture_fast_palette(&self, object: u32) -> Result<String, JsValue> {
        let (palette, pure_only) = self
            .session
            .texture_fast_palette(object)
            .map_err(js_error)?;
        let entries: Vec<FastPaletteEntry> = palette
            .into_iter()
            .map(|entry| FastPaletteEntry {
                rgb: entry.rgb,
                lab: entry.lab(),
                a: entry.a,
                b: entry.b,
            })
            .collect();
        serde_json::to_string(&serde_json::json!({
            "entries": entries,
            "pureOnly": pure_only,
        }))
        .map_err(js_error)
    }

    /// The active layer's image for the Fast shader, box-filtered to at most 2048 px:
    /// `[width u32 LE, height u32 LE, RGBA bytes]`; `color` selects the colour upload (empty for grey).
    #[wasm_bindgen(js_name = textureLayerImage)]
    pub fn texture_layer_image(
        &self,
        object: u32,
        slot: i32,
        color: bool,
    ) -> Result<Vec<u8>, JsValue> {
        let (layers, _) = self
            .session
            .texture_layers_and_options(object)
            .map_err(js_error)?;
        let layer = layers
            .into_iter()
            .find(|layer| layer.slot == slot)
            .ok_or_else(|| js_error("No such texture layer"))?;
        let Some((width, height, rgba)) = layer_texture_rgba(&layer, 2048, color) else {
            return Ok(Vec::new());
        };
        let mut out = Vec::with_capacity(8 + rgba.len());
        out.extend_from_slice(&(width as u32).to_le_bytes());
        out.extend_from_slice(&(height as u32).to_le_bytes());
        out.extend_from_slice(&rgba);
        Ok(out)
    }

    /// The active layer's cylindrical/spherical projection frame for the Fast shader:
    /// JSON `{mode, center, axis}`.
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
