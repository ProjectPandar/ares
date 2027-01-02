use ares_core::{GuiProfileSliceRequest, ProfileSliceRequest};
use wasm_bindgen::prelude::*;

use super::{PlaterSession, PresetCatalog, ProfileSliceOptions, js_error};

#[wasm_bindgen]
impl PlaterSession {
    /// The Flushing volumes dialog's data in the project's own presets, as Save Project composes
    /// them.
    #[wasm_bindgen(js_name = flushingVolumes)]
    pub fn flushing_volumes(&self, overrides_json: Option<String>) -> Result<String, JsValue> {
        let overrides = crate::parse_overrides(overrides_json.as_deref()).map_err(js_error)?;
        let data = self
            .session
            .flushing_volumes(&overrides)
            .map_err(js_error)?;
        serde_json::to_string(&data).map_err(js_error)
    }

    /// The Flushing volumes dialog's data in the selected presets' composition.
    #[wasm_bindgen(js_name = flushingVolumesWithProfiles)]
    pub fn flushing_volumes_with_profiles(
        &self,
        catalog: &PresetCatalog,
        selection_json: String,
        options_json: String,
    ) -> Result<String, JsValue> {
        let options = ProfileSliceOptions::parse(&options_json).map_err(js_error)?;
        let overrides = options.overrides();
        let data = self
            .session
            .flushing_volumes_with_profiles(GuiProfileSliceRequest(ProfileSliceRequest {
                filename: &self.filename,
                catalog_json: catalog.catalog_json(),
                selection_json: &selection_json,
                plate: None,
                overrides: &overrides,
                placement: ares_core::Placement::None,
            }))
            .map_err(js_error)?;
        serde_json::to_string(&data).map_err(js_error)
    }
}

/// The selection's flush keys after `auto_calc_flushing_volumes` (`Plater.cpp:6988-7026`) with no
/// model loaded: the 1-based `slots`' transitions, or every slot's without a list.
#[wasm_bindgen(js_name = recalculateFlushingVolumes)]
pub fn recalculate_flushing_volumes(
    catalog: &PresetCatalog,
    selection_json: String,
    options_json: String,
    slots: Option<Vec<i32>>,
) -> Result<String, JsValue> {
    let options = ProfileSliceOptions::parse(&options_json).map_err(js_error)?;
    let overrides = options.overrides();
    let data = ares_core::recalculate_flushing_volumes(
        GuiProfileSliceRequest(ProfileSliceRequest {
            // An empty model composes as an STL does: from the presets alone.
            filename: "selection.stl",
            catalog_json: catalog.catalog_json(),
            selection_json: &selection_json,
            plate: None,
            overrides: &overrides,
            placement: ares_core::Placement::None,
        }),
        slots,
    )
    .map_err(js_error)?;
    serde_json::to_string(&data).map_err(js_error)
}
