//! Two-step browser model open: read once, keep the parsed value, then finish
//! after the window answers the unit/multipart questions.

use ares_core::{
    LoadedModelFile, ModelFileDecisions, ModelUnitScale, finish_model_file, read_model_file,
};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

use crate::SceneData;
use crate::scene;

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct DecisionsJson {
    #[serde(default)]
    unit_scale: Option<String>,
    #[serde(default)]
    merge_multipart: bool,
}

impl DecisionsJson {
    pub(crate) fn parse(json: &str) -> Result<ModelFileDecisions, JsValue> {
        let parsed: Self = serde_json::from_str(json).map_err(|error| {
            JsValue::from_str(&format!("invalid model file decisions: {error}"))
        })?;
        let unit_scale = match parsed.unit_scale.as_deref() {
            None | Some("none") => None,
            Some("meters") => Some(ModelUnitScale::Meters),
            Some("inches") => Some(ModelUnitScale::Inches),
            Some(other) => {
                return Err(crate::plater::js_error(format!(
                    "unknown model unit scale: {other}"
                )));
            }
        };
        Ok(ModelFileDecisions {
            unit_scale,
            merge_multipart: parsed.merge_multipart,
        })
    }
}

#[wasm_bindgen]
pub struct ModelFileHandle {
    loaded: Option<LoadedModelFile>,
}

impl ModelFileHandle {
    pub(crate) fn take_loaded(&mut self) -> Result<LoadedModelFile, JsValue> {
        self.loaded
            .take()
            .ok_or_else(|| crate::plater::js_error("model file handle already finished"))
    }
}

#[wasm_bindgen(js_name = readModelFile)]
pub fn read_model_file_wasm(input: Vec<u8>, filename: String) -> Result<ModelFileHandle, JsValue> {
    let loaded = read_model_file(&filename, &input).map_err(crate::plater::js_error)?;
    Ok(ModelFileHandle {
        loaded: Some(loaded),
    })
}

#[wasm_bindgen]
impl ModelFileHandle {
    /// Typed `ModelFileInfo` JSON; the window formats its own messages.
    pub fn info(&self) -> String {
        serde_json::to_string(self.loaded.as_ref().expect("read handle is live").info())
            .expect("model file info serializes")
    }

    /// Finish the already parsed value without reading the bytes again.
    pub fn finish(
        &mut self,
        decisions_json: String,
        preferred_orientation: f64,
        bed_x: f64,
        bed_y: f64,
    ) -> Result<SceneData, JsValue> {
        let decisions = DecisionsJson::parse(&decisions_json)?;
        let loaded = self
            .loaded
            .take()
            .ok_or_else(|| crate::plater::js_error("model file handle already finished"))?;
        let info = loaded.info().clone();
        let format = info.format.word();
        let project = finish_model_file(loaded, decisions, preferred_orientation, [bed_x, bed_y])
            .map_err(crate::plater::js_error)?;
        Ok(scene::pack_project_scene(
            &project,
            format,
            Vec::new(),
            None,
            Some(info),
        ))
    }
}

/// Parsed model files collected for one Add Models action.
#[wasm_bindgen]
pub struct ModelFileBatch {
    files: Vec<(LoadedModelFile, ModelFileDecisions)>,
}

#[wasm_bindgen]
impl ModelFileBatch {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self { files: Vec::new() }
    }

    pub fn push(
        &mut self,
        handle: &mut ModelFileHandle,
        decisions_json: String,
    ) -> Result<(), JsValue> {
        let decisions = DecisionsJson::parse(&decisions_json)?;
        self.files.push((handle.take_loaded()?, decisions));
        Ok(())
    }
}

impl Default for ModelFileBatch {
    fn default() -> Self {
        Self::new()
    }
}

impl ModelFileBatch {
    pub(crate) fn take_files(&mut self) -> Vec<(LoadedModelFile, ModelFileDecisions)> {
        std::mem::take(&mut self.files)
    }
}
