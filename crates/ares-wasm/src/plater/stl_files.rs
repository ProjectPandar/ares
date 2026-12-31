//! Named STL input transport for `Plater::priv::load_files`.

use ares_core::ProfileSliceRequest;
use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};
use crate::profiles::{PresetCatalog, ProfileSliceOptions};

#[wasm_bindgen]
impl PlaterSession {
    #[wasm_bindgen(js_name = profileSettings)]
    pub fn profile_settings(
        &self,
        catalog: &PresetCatalog,
        selection_json: String,
        options_json: String,
    ) -> Result<String, JsValue> {
        let options = ProfileSliceOptions::parse(&options_json).map_err(js_error)?;
        let overrides = options.overrides();
        let settings = crate::poll_ready(self.session.profile_settings(
            ares_core::GuiProfileSliceRequest(ProfileSliceRequest {
                filename: &self.filename,
                catalog_json: catalog.catalog_json(),
                selection_json: &selection_json,
                plate: options.plate,
                overrides: &overrides,
                placement: options.placement(),
            }),
        ))
        .map_err(js_error)?
        .map_err(js_error)?;
        serde_json::to_string(&settings).map_err(js_error)
    }
}

#[wasm_bindgen(js_name = createPlaterSessionEmptyWithProfiles)]
pub fn create_plater_session_empty_with_profiles(
    catalog: &PresetCatalog,
    selection_json: String,
    options_json: String,
) -> Result<PlaterSession, JsValue> {
    let options = ProfileSliceOptions::parse(&options_json).map_err(js_error)?;
    let overrides = options.overrides();
    let request = ares_core::GuiProfileSliceRequest(ProfileSliceRequest {
        filename: "combined",
        catalog_json: catalog.catalog_json(),
        selection_json: &selection_json,
        plate: options.plate,
        overrides: &overrides,
        placement: options.placement(),
    });
    let session = ares_core::PlaterSession::load_empty_with_profiles(request).map_err(js_error)?;
    Ok(PlaterSession {
        session,
        filename: "combined".to_owned(),
    })
}
