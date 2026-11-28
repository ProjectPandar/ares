//! Byte import and current-preset transport around the core archive entry.

use super::{PlaterSession, ProfileSliceOptions, js_error};
use ares_core::{ConfigOverrides, LoadStrategy, ProfileSliceRequest};
use wasm_bindgen::prelude::*;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ImportOptions {
    strategy: u32,
    options: String,
}

#[wasm_bindgen(js_name = importThreeMf)]
pub async fn import_three_mf(
    input: Vec<u8>,
    filename: String,
    catalog_json: String,
    selection_json: String,
    options_json: String,
) -> Result<PlaterSession, JsValue> {
    let request: ImportOptions = serde_json::from_str(&options_json).map_err(js_error)?;
    let options = ProfileSliceOptions::parse(&request.options).map_err(js_error)?;
    let overrides = options.overrides();
    let imported = ares_core::import_three_mf(
        input,
        LoadStrategy::from_bits_retain(request.strategy),
        ProfileSliceRequest {
            filename: &filename,
            catalog_json: &catalog_json,
            selection_json: &selection_json,
            plate: options.plate,
            overrides: &overrides,
            placement: options.placement(),
        },
    )
    .await
    .map_err(js_error)?;
    Ok(PlaterSession {
        session: ares_core::PlaterSession::from_import(imported),
        filename,
    })
}

#[wasm_bindgen]
impl PlaterSession {
    #[wasm_bindgen(js_name = importInfoJson)]
    pub fn import_info_json(&self) -> String {
        serde_json::to_string(&self.session.import_info()).expect("import information serializes")
    }

    #[wasm_bindgen(js_name = importedProfileSettings)]
    pub async fn imported_profile_settings(
        &self,
        catalog_json: String,
        selection_json: String,
        options_json: String,
    ) -> Result<String, JsValue> {
        let options = ProfileSliceOptions::parse(&options_json).map_err(js_error)?;
        let overrides = options.overrides();
        let settings = self
            .session
            .profile_settings(ProfileSliceRequest {
                filename: &self.filename,
                catalog_json: &catalog_json,
                selection_json: &selection_json,
                plate: options.plate,
                overrides: &overrides,
                placement: options.placement(),
            })
            .await
            .map_err(js_error)?;
        serde_json::to_string(&settings).map_err(js_error)
    }

    #[wasm_bindgen(js_name = currentProfilesJson)]
    pub fn current_profiles_json(&self, overrides_json: String) -> Result<String, JsValue> {
        let overrides = ConfigOverrides::from_json(overrides_json.as_bytes()).map_err(js_error)?;
        let profiles = self
            .session
            .current_profiles(&overrides)
            .map_err(js_error)?;
        serde_json::to_string(&profiles).map_err(js_error)
    }
}
