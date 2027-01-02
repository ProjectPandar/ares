//! Browser coloured-import requests: the model handle, computation, matching,
//! preview arrays and applying the painted mesh.

use std::collections::HashMap;

use ares_core::{
    MtlLookup,
    texture_import::{
        ExistingFilament, FilamentKind, PaintedMesh, TextureComputeOutcome,
        TexturePaintingSettings, TexturedMatchState, TexturedMesh, compact_used_virtual_filaments,
        compute_texture_painting, decode_texture_rgb, do_auto_match, load_model_texture,
        original_face_colors, retarget_match,
    },
};
use js_sys::{Float32Array, Int32Array, Object, Reflect, Uint8Array, Uint32Array};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

fn js_error(message: impl ToString) -> JsValue {
    JsValue::from_str(&message.to_string())
}

#[derive(Deserialize)]
struct ExistingJson {
    hex: String,
    #[serde(default)]
    mixed: bool,
}

fn resource_name(name: &str) -> String {
    name.rsplit(['/', '\\'])
        .next()
        .unwrap_or(name)
        .trim_start_matches("./")
        .to_ascii_lowercase()
}

fn parse_resources(resources: js_sys::Array) -> Result<HashMap<String, Vec<u8>>, JsValue> {
    let mut files = HashMap::new();
    for value in resources.iter() {
        let pair: js_sys::Array = value
            .dyn_into()
            .map_err(|_| js_error("invalid texture import resource"))?;
        let name = pair
            .get(0)
            .as_string()
            .ok_or_else(|| js_error("invalid texture import resource name"))?;
        let bytes = js_sys::Uint8Array::new(&pair.get(1)).to_vec();
        files.insert(resource_name(&name), bytes);
    }
    Ok(files)
}

fn find_resource(files: &HashMap<String, Vec<u8>>, name: &str) -> Option<Vec<u8>> {
    files
        .get(&resource_name(name))
        .or_else(|| files.get(name))
        .cloned()
}

#[wasm_bindgen]
pub struct TextureImportHandle {
    mesh: Option<TexturedMesh>,
    painted: Option<PaintedMesh>,
    state: Option<TexturedMatchState>,
}

/// Loads the model's texture mesh (`Model.cpp:357-457`) from the file and its
/// sibling MTL/texture resources.
#[wasm_bindgen(js_name = loadTextureImport)]
pub fn load_texture_import(
    input: Vec<u8>,
    filename: String,
    resources: js_sys::Array,
) -> Result<TextureImportHandle, JsValue> {
    let files = parse_resources(resources)?;
    let resolve_mtl = |_source: &str, name: &str| match find_resource(&files, name) {
        Some(bytes) => MtlLookup::Readable(bytes),
        None => MtlLookup::Missing,
    };
    let resolve_texture = |_source: &str, name: &str| find_resource(&files, name);
    let mesh = load_model_texture(&input, &filename, &resolve_mtl, &resolve_texture)
        .map_err(|error| js_error(error.to_string()))?;
    Ok(TextureImportHandle {
        mesh,
        painted: None,
        state: None,
    })
}

fn set(object: &Object, key: &str, value: &JsValue) {
    let _ = Reflect::set(object, &JsValue::from_str(key), value);
}

fn float32_array(values: &[f32]) -> JsValue {
    Float32Array::from(values).into()
}

fn uint8_array(values: &[u8]) -> JsValue {
    Uint8Array::from(values).into()
}

fn preview_face_uvs(mesh: &TexturedMesh) -> Vec<f32> {
    let mut values: Vec<f32> = Vec::with_capacity(mesh.indices.len() * 6);
    for (face_index, face) in mesh.indices.iter().enumerate() {
        for corner in 0..3 {
            let uv = if mesh.has_face_uvs() {
                mesh.uv_indices
                    .get(face_index)
                    .and_then(|indices| indices.get(corner))
                    .and_then(|&index| mesh.uv_coords.get(index as usize))
                    .copied()
                    .unwrap_or([0.0, 0.0])
            } else {
                face.get(corner)
                    .and_then(|&index| mesh.uvs.get(index as usize))
                    .copied()
                    .unwrap_or([0.0, 0.0])
            };
            values.extend_from_slice(&uv);
        }
    }
    values
}

fn original_preview(mesh: &TexturedMesh) -> Result<Object, JsValue> {
    let object = Object::new();
    let positions: Vec<f32> = mesh.vertices.iter().flatten().copied().collect();
    let indices: Vec<u32> = mesh.indices.iter().flatten().copied().collect();
    let colors: Vec<u8> = original_face_colors(mesh)
        .unwrap_or_else(|| vec![[178, 178, 178]; mesh.indices.len()])
        .into_iter()
        .flatten()
        .collect();
    set(&object, "positions", &float32_array(&positions));
    set(
        &object,
        "indices",
        &Uint32Array::from(indices.as_slice()).into(),
    );
    set(&object, "colors", &uint8_array(&colors));
    set(&object, "flatShading", &JsValue::TRUE);
    if !mesh.textures.is_empty() {
        let textures = js_sys::Array::new();
        for image in &mesh.textures {
            let texture = Object::new();
            match decode_texture_rgb(image) {
                Some((width, height, pixels)) => {
                    set(&texture, "width", &JsValue::from_f64(width as f64));
                    set(&texture, "height", &JsValue::from_f64(height as f64));
                    set(&texture, "pixels", &uint8_array(&pixels));
                }
                None => {
                    set(&texture, "width", &0.into());
                    set(&texture, "height", &0.into());
                    set(&texture, "pixels", &Uint8Array::new_with_length(0).into());
                }
            }
            textures.push(&texture);
        }
        set(&object, "textures", &textures.into());
        set(&object, "uvs", &float32_array(&preview_face_uvs(mesh)));
        let has_mapping = !mesh.material_texture_map.is_empty();
        let mut face_ids = Vec::with_capacity(mesh.indices.len());
        for face_index in 0..mesh.indices.len() {
            let material = mesh.material_ids.get(face_index).copied().unwrap_or(-1);
            let texture_id = if has_mapping
                && material >= 0
                && (material as usize) < mesh.material_texture_map.len()
            {
                mesh.material_texture_map[material as usize]
            } else if !mesh.textures.is_empty() {
                0
            } else {
                -1
            };
            face_ids.push(texture_id);
        }
        set(
            &object,
            "faceTextureIds",
            &Int32Array::from(face_ids.as_slice()).into(),
        );
    }
    Ok(object)
}

fn painted_preview(painted: &PaintedMesh) -> Object {
    let object = Object::new();
    let positions: Vec<f32> = painted.vertices.iter().flatten().copied().collect();
    let indices: Vec<u32> = painted.indices.iter().flatten().copied().collect();
    let colors: Vec<u8> = painted.face_colors.iter().flatten().copied().collect();
    set(&object, "positions", &float32_array(&positions));
    set(
        &object,
        "indices",
        &Uint32Array::from(indices.as_slice()).into(),
    );
    set(&object, "colors", &uint8_array(&colors));
    set(&object, "flatShading", &JsValue::TRUE);
    object
}

impl TextureImportHandle {
    pub(crate) fn parts(&self) -> Option<(&PaintedMesh, &TexturedMatchState)> {
        Some((self.painted.as_ref()?, self.state.as_ref()?))
    }
}

#[wasm_bindgen]
impl TextureImportHandle {
    /// Tiny load summary; geometry arrives through `previewMesh`.
    pub fn info(&self) -> Result<String, JsValue> {
        serde_json::to_string(&serde_json::json!({
            "hasImportableTexture": self
                .mesh
                .as_ref()
                .is_some_and(|mesh| mesh.has_importable_texture()),
        }))
        .map_err(js_error)
    }

    /// Runs the texture-painting computation and returns only the cluster
    /// colours; the painted mesh stays in the handle.
    pub fn compute(
        &mut self,
        target_colors: u32,
        smooth_level: u32,
        repair_decision: &str,
        cancel: Option<js_sys::Function>,
    ) -> Result<String, JsValue> {
        let mesh = self
            .mesh
            .as_ref()
            .ok_or_else(|| js_error("Texture import has no texture."))?;
        let repair = match repair_decision {
            "ask" => ares_core::texture_import::MeshRepairDecision::Ask,
            "repair" => ares_core::texture_import::MeshRepairDecision::RepairAndImport,
            "none" => ares_core::texture_import::MeshRepairDecision::ImportWithoutRepair,
            other => return Err(js_error(format!("unknown repair decision: {other}"))),
        };
        let settings = TexturePaintingSettings {
            target_colors_num: target_colors as usize,
            smooth_weight: f64::from(smooth_level) / 10.0,
            mesh_repair_decision: repair,
            ..TexturePaintingSettings::default()
        };
        let cancelled = || {
            cancel.as_ref().is_some_and(|callback| {
                callback
                    .call0(&JsValue::UNDEFINED)
                    .ok()
                    .and_then(|value| value.as_bool())
                    .unwrap_or(false)
            })
        };
        match compute_texture_painting(mesh, &settings, &cancelled) {
            Ok(TextureComputeOutcome::Painted(painted)) => {
                let clusters = painted.cluster_colors.clone();
                self.painted = Some(painted);
                self.state = None;
                serde_json::to_string(&serde_json::json!({
                    "status": "ready",
                    "clusterColors": clusters,
                }))
                .map_err(js_error)
            }
            Ok(TextureComputeOutcome::NeedsRepair) => Ok("{\"status\":\"needsRepair\"}".to_owned()),
            Err(ares_core::SliceError::Canceled) => Ok("{\"status\":\"cancelled\"}".to_owned()),
            Err(error) => Err(js_error(error.to_string())),
        }
    }

    /// Stores and returns `do_auto_match` over the last painted clusters.
    #[wasm_bindgen(js_name = matchState)]
    pub fn match_state(
        &mut self,
        existing_json: &str,
        auto_merge: bool,
    ) -> Result<String, JsValue> {
        let painted = self
            .painted
            .as_ref()
            .ok_or_else(|| js_error("No painted mesh to match."))?;
        let entries: Vec<ExistingJson> = serde_json::from_str(existing_json).map_err(js_error)?;
        let existing: Vec<ExistingFilament> = entries
            .into_iter()
            .map(|entry| ExistingFilament {
                color: crate::plater::parse_hex_color(&entry.hex),
                kind: if entry.mixed {
                    FilamentKind::ExistingMixed
                } else {
                    FilamentKind::ExistingPhysical
                },
                hex: entry.hex,
            })
            .collect();
        let mut state = do_auto_match(&painted.cluster_colors, &existing, auto_merge);
        compact_used_virtual_filaments(&mut state);
        let result = serde_json::to_string(&state).map_err(js_error)?;
        self.state = Some(state);
        Ok(result)
    }

    /// A filament popup pick; updates the engine state in place.
    pub fn retarget(&mut self, cluster_index: u32, filament_index: u32) -> Result<String, JsValue> {
        let state = self
            .state
            .as_ref()
            .ok_or_else(|| js_error("No filament mapping yet."))?;
        let next = retarget_match(state, cluster_index as usize, filament_index as usize)
            .map_err(|error| js_error(error.to_string()))?;
        let result = serde_json::to_string(&next).map_err(js_error)?;
        self.state = Some(next);
        Ok(result)
    }

    /// Typed preview arrays for the requested mesh; buffers are transferable.
    #[wasm_bindgen(js_name = previewMesh)]
    pub fn preview_mesh(&self, kind: &str) -> Result<Object, JsValue> {
        match kind {
            "original" => {
                let mesh = self
                    .mesh
                    .as_ref()
                    .ok_or_else(|| js_error("Texture import has no texture."))?;
                original_preview(mesh)
            }
            "painted" => self
                .painted
                .as_ref()
                .map(painted_preview)
                .ok_or_else(|| js_error("No painted mesh yet.")),
            other => Err(js_error(format!("unknown preview kind: {other}"))),
        }
    }
}
