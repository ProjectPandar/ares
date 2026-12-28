//! Plate spiral-vase mode (`PartPlate.cpp:423-440,575-596,4904-4938`; `PlateSettingsDialog.cpp:455-459,629-640`).
use ares_core::{PlateSpiralMode, PlateSpiralModeChoice};
use serde::Serialize;
use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

#[derive(Serialize)]
struct ModeJson {
    choice: &'static str,
    effective: bool,
    notice: String,
}

fn choice_name(choice: PlateSpiralModeChoice) -> &'static str {
    match choice {
        PlateSpiralModeChoice::SameAsGlobal => "same",
        PlateSpiralModeChoice::Enable => "enable",
        PlateSpiralModeChoice::Disable => "disable",
    }
}

#[wasm_bindgen]
impl PlaterSession {
    /// The plate's own choice, its effective mode and the spiral-mode notice text.
    #[wasm_bindgen(js_name = plateSpiralMode)]
    pub fn plate_spiral_mode(&self, plate: usize) -> Result<String, JsValue> {
        let mode: PlateSpiralMode = self.session.plate_spiral_mode(plate).map_err(js_error)?;
        Ok(serde_json::to_string(&ModeJson {
            choice: choice_name(mode.choice),
            effective: mode.effective,
            notice: mode.notice,
        })
        .expect("plate spiral mode serializes"))
    }

    /// `PartPlate::set_spiral_vase_mode`: `null` erases the plate key, `true` enables (no-op when
    /// already effective), `false` disables. Returns the new layout only when the plate changed.
    #[wasm_bindgen(js_name = setPlateSpiralMode)]
    pub fn set_plate_spiral_mode(
        &mut self,
        plate: usize,
        value: Option<bool>,
    ) -> Result<Option<String>, JsValue> {
        let changed = self
            .session
            .set_plate_spiral_mode(plate, value)
            .map_err(js_error)?;
        Ok(if changed { Some(self.layout()?) } else { None })
    }

    /// The sidebar's edited global process config, compared by the vase settings setter.
    #[wasm_bindgen(js_name = setGlobalProcessOverrides)]
    pub fn set_global_process_overrides(
        &mut self,
        overrides_json: Option<String>,
    ) -> Result<(), JsValue> {
        let overrides = crate::parse_overrides(overrides_json.as_deref()).map_err(js_error)?;
        self.session.set_global_process_overrides(overrides);
        Ok(())
    }
}
