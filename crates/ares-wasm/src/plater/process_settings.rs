//! Object menu Copy/Paste Process Settings (`GUI_ObjectList.cpp:1398-1494`).

use wasm_bindgen::prelude::*;

use ares_core::ProcessSettingsClipboard;
use ares_core::plater::ProcessSettingsTarget;
use ares_core::{GuiProfileSliceRequest, ProfileSliceRequest};

use super::{PlaterSession, PresetCatalog, ProfileSliceOptions, js_error};

fn target(object: usize, volume: Option<usize>) -> ProcessSettingsTarget {
    match volume {
        Some(volume) => ProcessSettingsTarget::Volume { object, volume },
        None => ProcessSettingsTarget::Object { object },
    }
}

fn targets(json: &str) -> Result<Vec<ProcessSettingsTarget>, JsValue> {
    let entries: Vec<(usize, Option<usize>)> = serde_json::from_str(json).map_err(js_error)?;
    Ok(entries
        .into_iter()
        .map(|(object, volume)| target(object, volume))
        .collect())
}

#[wasm_bindgen]
impl PlaterSession {
    #[wasm_bindgen(js_name = copyProcessSettings)]
    pub fn copy_process_settings(
        &self,
        object: usize,
        volume: Option<usize>,
    ) -> Result<String, JsValue> {
        let clipboard = self
            .session
            .copy_process_settings(target(object, volume))
            .map_err(js_error)?;
        serde_json::to_string(&clipboard).map_err(js_error)
    }

    #[wasm_bindgen(js_name = pasteProcessSettings)]
    pub fn paste_process_settings(
        &mut self,
        targets_json: String,
        clipboard_json: String,
        catalog: &PresetCatalog,
        selection_json: String,
        options_json: String,
    ) -> Result<bool, JsValue> {
        let targets = targets(&targets_json)?;
        let clipboard: ProcessSettingsClipboard =
            serde_json::from_str(&clipboard_json).map_err(js_error)?;
        let options = ProfileSliceOptions::parse(&options_json).map_err(js_error)?;
        let overrides = options.overrides();
        let request = GuiProfileSliceRequest(ProfileSliceRequest {
            filename: &self.filename,
            catalog_json: catalog.catalog_json(),
            selection_json: &selection_json,
            plate: options.plate,
            overrides: &overrides,
            placement: options.placement(),
        });
        self.session
            .paste_process_settings(&targets, &clipboard, request)
            .map_err(js_error)
    }
}
