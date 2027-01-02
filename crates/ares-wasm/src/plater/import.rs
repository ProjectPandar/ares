//! Byte import and current-preset transport around the core archive entry.

use super::{PlaterSession, PresetCatalog, ProfileSliceOptions, js_error};
use ares_core::{ConfigOverrides, LoadStrategy, ProfileSliceRequest};
use wasm_bindgen::prelude::*;

#[derive(serde::Serialize)]
struct PublishedOpenJson<'a> {
    #[serde(flatten)]
    report: &'a ares_core::PublishedOpenReport,
    notifications: Vec<String>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ImportOptions {
    strategy: u32,
    options: String,
    current_catalog: Option<String>,
    #[serde(default)]
    installed_filaments: Vec<String>,
}

async fn import_three_mf_inner(
    input: Vec<u8>,
    filename: String,
    catalog_json: &str,
    selection_json: &str,
    options_json: &str,
) -> Result<PlaterSession, JsValue> {
    let request: ImportOptions = serde_json::from_str(options_json).map_err(js_error)?;
    let options = ProfileSliceOptions::parse(&request.options).map_err(js_error)?;
    let overrides = options.overrides();
    let catalog_json = request.current_catalog.as_deref().unwrap_or(catalog_json);
    let imported = ares_core::import_three_mf(
        input,
        LoadStrategy::from_bits_retain(request.strategy),
        ProfileSliceRequest {
            filename: &filename,
            catalog_json,
            selection_json,
            plate: options.plate,
            overrides: &overrides,
            placement: options.placement(),
        },
    )
    .await
    .map_err(js_error)?;
    let session = ares_core::PlaterSession::from_import_with_presets(
        imported,
        &filename,
        catalog_json,
        &request.installed_filaments,
    )
    .map_err(js_error)?;
    Ok(PlaterSession {
        session,
        filename,
        calibration_edits: None,
        hand_over: None,
    })
}

#[wasm_bindgen(js_name = importThreeMf)]
pub async fn import_three_mf(
    input: Vec<u8>,
    filename: String,
    catalog_json: String,
    selection_json: String,
    options_json: String,
) -> Result<PlaterSession, JsValue> {
    import_three_mf_inner(
        input,
        filename,
        &catalog_json,
        &selection_json,
        &options_json,
    )
    .await
}

#[wasm_bindgen(js_name = importThreeMfWithCatalog)]
pub fn import_three_mf_with_catalog(
    input: Vec<u8>,
    filename: String,
    catalog: &PresetCatalog,
    selection_json: String,
    options_json: String,
) -> Result<PlaterSession, JsValue> {
    crate::poll_ready(import_three_mf_inner(
        input,
        filename,
        catalog.catalog_json(),
        &selection_json,
        &options_json,
    ))
    .map_err(js_error)?
}

#[wasm_bindgen]
impl PlaterSession {
    #[wasm_bindgen(js_name = selectionCatalogJson)]
    pub fn selection_catalog_json(
        &self,
        catalog: &PresetCatalog,
        selection_json: String,
    ) -> Result<String, JsValue> {
        self.session
            .selection_catalog_json(&catalog.handle, &selection_json)
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = importInfoJson)]
    pub fn import_info_json(&self) -> String {
        serde_json::to_string(&self.session.import_info()).expect("import information serializes")
    }

    #[wasm_bindgen(js_name = publishedOpenJson)]
    pub fn published_open_json(&self) -> String {
        let Some(report) = self.session.published_open() else {
            return "null".to_owned();
        };
        serde_json::to_string(&PublishedOpenJson {
            report,
            notifications: report.notifications(),
        })
        .expect("published open report serializes")
    }

    #[wasm_bindgen(js_name = openedPresetsJson)]
    pub fn opened_presets_json(&self) -> String {
        serde_json::to_string(&self.session.opened_presets()).expect("opened presets serialize")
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
