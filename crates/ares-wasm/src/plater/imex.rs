use ares_core::{GuiProfileSliceRequest, PlateImexModes, ProfileSliceRequest};
use serde::Serialize;
use wasm_bindgen::prelude::*;

use super::{PlaterSession, PresetCatalog, ProfileSliceOptions, js_error};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ImexPlateView {
    stored: String,
    effective: String,
    kind: &'static str,
    conflict: bool,
    head_filament_map: std::collections::BTreeMap<i32, i32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ImexModesView {
    is_imex: bool,
    choices: Vec<String>,
    head_filaments: std::collections::BTreeMap<i32, Vec<i32>>,
    plates: Vec<ImexPlateView>,
}

fn view(modes: PlateImexModes) -> String {
    let view = ImexModesView {
        is_imex: modes.is_imex,
        choices: modes.choices,
        head_filaments: modes.head_filaments,
        plates: modes
            .plates
            .into_iter()
            .map(|plate| ImexPlateView {
                stored: plate.stored,
                effective: plate.effective,
                kind: plate.kind,
                conflict: plate.conflict,
                head_filament_map: plate.head_filament_map,
            })
            .collect(),
    };
    serde_json::to_string(&view).expect("IMEX modes serialize")
}

#[wasm_bindgen]
impl PlaterSession {
    /// The opened project's IDEX/IQEX state (`is_imex`, choices and per-plate stored, effective,
    /// kind, conflict).
    #[wasm_bindgen(js_name = plateImexModes)]
    pub fn plate_imex_modes(&self) -> Result<String, JsValue> {
        self.session.plate_imex_modes().map(view).map_err(js_error)
    }

    /// The IDEX/IQEX state composed with the project's option overrides.
    #[wasm_bindgen(js_name = plateImexModesWithOverrides)]
    pub fn plate_imex_modes_with_overrides(&self, overrides_json: &str) -> Result<String, JsValue> {
        let overrides = crate::parse_overrides(Some(overrides_json)).map_err(js_error)?;
        self.session
            .plate_imex_modes_with_overrides(&overrides)
            .map(view)
            .map_err(js_error)
    }

    /// The IDEX/IQEX state composed from the selected presets and their edits.
    #[wasm_bindgen(js_name = plateImexModesWithProfiles)]
    pub fn plate_imex_modes_with_profiles(
        &self,
        catalog: &PresetCatalog,
        request_json: &str,
    ) -> Result<String, JsValue> {
        let (selection, options): (String, String) =
            serde_json::from_str(request_json).map_err(js_error)?;
        let options = ProfileSliceOptions::parse(&options).map_err(js_error)?;
        let overrides = options.overrides();
        self.session
            .plate_imex_modes_with_profiles(GuiProfileSliceRequest(ProfileSliceRequest {
                filename: &self.filename,
                catalog_json: catalog.catalog_json(),
                selection_json: &selection,
                plate: None,
                overrides: &overrides,
                placement: ares_core::Placement::None,
            }))
            .map(view)
            .map_err(js_error)
    }
}
