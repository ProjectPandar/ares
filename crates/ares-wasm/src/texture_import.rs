//! Browser coloured-import requests: load a textured model, compute its
//! painted mesh (cancellable), and match clusters to project filaments.

use std::collections::HashMap;

use ares_core::{
    MtlLookup,
    texture_import::{
        ExistingFilament, PaintedMesh, TextureComputeOutcome, TexturePaintingSettings,
        TexturedMesh, compute_texture_painting, do_auto_match, load_model_texture,
        original_face_colors,
    },
};
use wasm_bindgen::prelude::*;

fn js_error(message: impl ToString) -> JsValue {
    JsValue::from_str(&message.to_string())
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

fn find_resource(files: &HashMap<String, Vec<u8>>, filename: &str, name: &str) -> Option<Vec<u8>> {
    let _ = filename;
    files
        .get(&resource_name(name))
        .or_else(|| files.get(name))
        .cloned()
}

#[wasm_bindgen]
pub struct TextureImportHandle {
    mesh: Option<TexturedMesh>,
    painted: Option<PaintedMesh>,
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
    let resolve_mtl = |source: &str, name: &str| match find_resource(&files, source, name) {
        Some(bytes) => MtlLookup::Readable(bytes),
        None => MtlLookup::Missing,
    };
    let resolve_texture = |source: &str, name: &str| find_resource(&files, source, name);
    let mesh = load_model_texture(&input, &filename, &resolve_mtl, &resolve_texture)
        .map_err(|error| js_error(error.to_string()))?;
    Ok(TextureImportHandle {
        mesh,
        painted: None,
    })
}

#[wasm_bindgen]
impl TextureImportHandle {
    /// The load summary and the Original preview mesh.
    pub fn info(&self) -> Result<String, JsValue> {
        let Some(mesh) = &self.mesh else {
            return serde_json::to_string(&serde_json::json!({
                "hasImportableTexture": false,
            }))
            .map_err(js_error);
        };
        let original_colors = original_face_colors(mesh).unwrap_or_default();
        serde_json::to_string(&serde_json::json!({
            "hasImportableTexture": mesh.has_importable_texture(),
            "vertices": mesh.vertices,
            "indices": mesh.indices,
            "originalColors": original_colors,
        }))
        .map_err(js_error)
    }

    /// Runs the texture-painting computation. `cancel` is polled periodically;
    /// cancellation returns `{"status":"cancelled"}`.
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
                self.painted = Some(painted.clone());
                serde_json::to_string(&serde_json::json!({
                    "status": "ready",
                    "painted": painted,
                }))
                .map_err(js_error)
            }
            Ok(TextureComputeOutcome::NeedsRepair) => Ok("{\"status\":\"needsRepair\"}".to_owned()),
            Err(ares_core::SliceError::Canceled) => Ok("{\"status\":\"cancelled\"}".to_owned()),
            Err(error) => Err(js_error(error.to_string())),
        }
    }

    /// Runs `do_auto_match` for the last painted clusters.
    #[wasm_bindgen(js_name = matchState)]
    pub fn match_state(&self, existing_json: &str, auto_merge: bool) -> Result<String, JsValue> {
        let painted = self
            .painted
            .as_ref()
            .ok_or_else(|| js_error("No painted mesh to match."))?;
        let existing_hexes: Vec<String> = serde_json::from_str(existing_json).map_err(js_error)?;
        let existing: Vec<ExistingFilament> = existing_hexes
            .iter()
            .map(|hex| ExistingFilament {
                color: crate::plater::parse_hex_color(hex),
                hex: hex.clone(),
            })
            .collect();
        let state = do_auto_match(&painted.cluster_colors, &existing, auto_merge);
        serde_json::to_string(&state).map_err(js_error)
    }
}
