//! Process settings and height ranges copied between object list rows
//! (`docs/architecture/2026-12-25-object-settings-clipboard.md`).

use ares_core::{GuiProfileSliceRequest, ProfileSliceRequest, SliceError};
use wasm_bindgen::prelude::*;

use super::clipboard::PlaterClipboard;
use super::{PlaterSession, PresetCatalog, ProfileSliceOptions, js_error};

/// `[object, volume]` rows; an object's own row has no volume.
fn rows(json: &str) -> Result<Vec<(usize, Option<usize>)>, JsValue> {
    serde_json::from_str(json).map_err(js_error)
}

#[wasm_bindgen]
impl PlaterSession {
    /// "Copy Process Settings" (`ObjectList::copy_settings_to_clipboard`).
    #[wasm_bindgen(js_name = copySettings)]
    pub fn copy_settings(
        &self,
        object: usize,
        volume: Option<usize>,
        clipboard: &mut PlaterClipboard,
    ) -> Result<(), JsValue> {
        self.session
            .copy_settings(object, volume, &mut clipboard.settings)
            .map_err(js_error)
    }

    /// "Paste Process Settings" (`ObjectList::paste_settings_into_list`) with the loaded project's
    /// presets.
    #[wasm_bindgen(js_name = pasteSettings)]
    pub fn paste_settings(
        &mut self,
        rows_json: &str,
        clipboard: &PlaterClipboard,
        overrides_json: &str,
    ) -> Result<(), JsValue> {
        let overrides = crate::parse_overrides(Some(overrides_json)).map_err(js_error)?;
        self.session
            .paste_settings(&rows(rows_json)?, &clipboard.settings, &overrides)
            .map_err(js_error)
    }

    /// `pasteSettings` with the same preset options as slicing.
    #[wasm_bindgen(js_name = pasteSettingsWithProfiles)]
    pub fn paste_settings_with_profiles(
        &mut self,
        rows_json: &str,
        clipboard: &PlaterClipboard,
        catalog: &PresetCatalog,
        request_json: &str,
    ) -> Result<(), JsValue> {
        let (selection, options): (String, String) =
            serde_json::from_str(request_json).map_err(js_error)?;
        let options = ProfileSliceOptions::parse(&options).map_err(js_error)?;
        let overrides = options.overrides();
        self.session
            .paste_settings_with_profiles(
                &rows(rows_json)?,
                &clipboard.settings,
                GuiProfileSliceRequest(ProfileSliceRequest {
                    filename: &self.filename,
                    catalog_json: catalog.catalog_json(),
                    selection_json: &selection,
                    plate: None,
                    overrides: &overrides,
                    placement: ares_core::Placement::None,
                }),
            )
            .map_err(js_error)
    }

    /// Copies all height ranges of the object, or adds those with the `[min, max]` pairs of
    /// `limits` (`ObjectList::copy_layers_to_clipboard`).
    #[wasm_bindgen(js_name = copyLayerRanges)]
    pub fn copy_layer_ranges(
        &self,
        object: usize,
        limits: Option<Vec<f64>>,
        clipboard: &mut PlaterClipboard,
    ) -> Result<(), JsValue> {
        if limits.as_ref().is_some_and(|limits| limits.len() % 2 != 0) {
            return Err(js_error(SliceError::InvalidInput(
                "limits must be [min, max] pairs".to_owned(),
            )));
        }
        let limits = limits.as_ref().map(|limits| limits.as_chunks::<2>().0);
        self.session
            .copy_layer_ranges(object, limits, &mut clipboard.settings)
            .map_err(js_error)
    }

    /// Adds the copied height ranges to the object (`ObjectList::paste_layers_into_list`).
    #[wasm_bindgen(js_name = pasteLayerRanges)]
    pub fn paste_layer_ranges(
        &mut self,
        object: usize,
        clipboard: &PlaterClipboard,
    ) -> Result<(), JsValue> {
        self.session
            .paste_layer_ranges(object, &clipboard.settings)
            .map_err(js_error)
    }
}
