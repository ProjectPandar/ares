//! Browser coloured-import requests: the model handle, computation, matching,
//! preview arrays and applying the painted mesh.

use std::collections::HashMap;

use ares_core::{
    ColorDecomposeMode, MtlLookup,
    texture_import::{
        AutoMixMode, ExistingFilament, FilamentKind, PaintedMesh, TextureComputeOutcome,
        TexturePaintingSettings, TexturedMatchState, TexturedMesh, apply_decomposed_mixed,
        compact_used_virtual_filaments, compute_texture_painting, decompose_dialog_state,
        do_auto_match, load_model_texture, reset_auto_mix, retarget_match,
    },
};
use serde::Deserialize;
mod preview;

use js_sys::Object;
use preview::{original_preview, painted_preview};
use wasm_bindgen::prelude::*;

fn parse_decompose_mode(mode: &str) -> Result<ColorDecomposeMode, JsValue> {
    match mode {
        "materialList" | "MaterialList" => Ok(ColorDecomposeMode::MaterialList),
        "cmyw" | "CMYW" => Ok(ColorDecomposeMode::Cmyw),
        "rybw" | "RYBW" => Ok(ColorDecomposeMode::Rybw),
        other => Err(js_error(format!("unknown decompose mode: {other}"))),
    }
}

fn js_error(message: impl ToString) -> JsValue {
    JsValue::from_str(&message.to_string())
}

#[derive(Deserialize)]
struct ExistingJson {
    hex: String,
    mixed: bool,
    preset: String,
    components: Vec<usize>,
    ratios: Vec<i32>,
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
    existing: Vec<ExistingFilament>,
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
        existing: Vec::new(),
    })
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
                preset: entry.preset,
                components: entry.components,
                ratios: entry.ratios,
            })
            .collect();
        let mut state = do_auto_match(&painted.cluster_colors, &existing, auto_merge);
        compact_used_virtual_filaments(&mut state);
        let result = serde_json::to_string(&state).map_err(js_error)?;
        self.state = Some(state);
        self.existing = existing;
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

    /// One-click auto-mix (`apply_auto_standard_mix`, `:3105-3202`).
    #[wasm_bindgen(js_name = autoMix)]
    pub fn auto_mix(&mut self, mode: &str) -> Result<String, JsValue> {
        let mode = match mode {
            "cmyw" | "CMYW" => AutoMixMode::Cmyw,
            "rybw" | "RYBW" => AutoMixMode::Rybw,
            other => return Err(js_error(format!("unknown auto-mix mode: {other}"))),
        };
        let state = self
            .state
            .as_mut()
            .ok_or_else(|| js_error("No filament mapping yet."))?;
        ares_core::texture_import::auto_mix(state, mode);
        serde_json::to_string(state).map_err(js_error)
    }

    /// Reset auto-mix back to the baseline match (`:3204-3232`).
    #[wasm_bindgen(js_name = resetAutoMix)]
    pub fn reset_auto_mix(&mut self, auto_merge: bool) -> Result<String, JsValue> {
        let painted = self
            .painted
            .as_ref()
            .ok_or_else(|| js_error("No painted mesh to match."))?;
        let state = self
            .state
            .as_ref()
            .ok_or_else(|| js_error("No filament mapping yet."))?;
        let next = reset_auto_mix(state, &painted.cluster_colors, &self.existing, auto_merge);
        let result = serde_json::to_string(&next).map_err(js_error)?;
        self.state = Some(next);
        Ok(result)
    }

    /// "+ Add Material" (`:3403-3419`).
    #[wasm_bindgen(js_name = addMaterial)]
    pub fn add_material(&mut self, cluster_index: u32, hex: &str) -> Result<String, JsValue> {
        let state = self
            .state
            .as_mut()
            .ok_or_else(|| js_error("No filament mapping yet."))?;
        ares_core::texture_import::add_material(state, cluster_index as usize, hex);
        serde_json::to_string(state).map_err(js_error)
    }

    /// Decompose Color dialog data for one row and preferred material type.
    #[wasm_bindgen(js_name = decomposeDialog)]
    pub fn decompose_dialog(
        &self,
        cluster_index: u32,
        preferred_type: Option<String>,
    ) -> Result<String, JsValue> {
        let state = self
            .state
            .as_ref()
            .ok_or_else(|| js_error("No filament mapping yet."))?;
        let dialog =
            decompose_dialog_state(state, cluster_index as usize, preferred_type.as_deref());
        serde_json::to_string(&dialog).map_err(js_error)
    }

    /// Apply one Decompose Color result (`:3244-3357`).
    #[wasm_bindgen(js_name = applyDecompose)]
    pub fn apply_decompose(
        &mut self,
        cluster_index: u32,
        mode: &str,
        preferred_type: &str,
    ) -> Result<String, JsValue> {
        let mode = parse_decompose_mode(mode)?;
        let state = self
            .state
            .as_mut()
            .ok_or_else(|| js_error("No filament mapping yet."))?;
        apply_decomposed_mixed(state, cluster_index as usize, mode, preferred_type);
        serde_json::to_string(state).map_err(js_error)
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
