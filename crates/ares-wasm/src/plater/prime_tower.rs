use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

#[wasm_bindgen]
impl PlaterSession {
    /// Prime tower previews of every plate (`PlaterSession::prime_tower_previews`), as JSON.
    #[wasm_bindgen(js_name = primeTowerPreviews)]
    pub fn prime_tower_previews(&self) -> Result<String, JsValue> {
        self.prime_tower_json(self.session.prime_tower_previews())
    }

    #[wasm_bindgen(js_name = primeTowerPreviewsWithOverrides)]
    pub fn prime_tower_previews_with_overrides(
        &self,
        overrides_json: &str,
    ) -> Result<String, JsValue> {
        let overrides = crate::parse_overrides(Some(overrides_json)).map_err(js_error)?;
        self.prime_tower_json(self.session.prime_tower_previews_with_overrides(&overrides))
    }

    #[wasm_bindgen(js_name = primeTowerPreviewsWithProfiles)]
    pub fn prime_tower_previews_with_profiles(
        &self,
        catalog: &crate::PresetCatalog,
        request_json: &str,
    ) -> Result<String, JsValue> {
        let (selection, options): (String, String) =
            serde_json::from_str(request_json).map_err(js_error)?;
        let options = crate::ProfileSliceOptions::parse(&options).map_err(js_error)?;
        let overrides = options.overrides();
        self.prime_tower_json(self.session.prime_tower_previews_with_profiles(
            crate::GuiProfileSliceRequest(crate::ProfileSliceRequest {
                filename: &self.filename,
                catalog_json: catalog.catalog_json(),
                selection_json: &selection,
                plate: None,
                overrides: &overrides,
                placement: ares_core::Placement::None,
            }),
        ))
    }

    fn prime_tower_json(
        &self,
        previews: Result<Vec<ares_core::PrimeTowerPreview>, ares_core::SliceError>,
    ) -> Result<String, JsValue> {
        let previews = previews.map_err(js_error)?;
        serde_json::to_string(&previews).map_err(|error| JsValue::from_str(&error.to_string()))
    }
}
