use ares_core::{NozzleCountDialog, NozzleCountPrinter, NozzleVolumeType};
use serde::Serialize;
use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

fn volume_types(volume_types: &str) -> Result<Vec<NozzleVolumeType>, JsValue> {
    serde_json::from_str(volume_types).map_err(js_error)
}

fn json(value: &impl Serialize) -> Result<String, JsValue> {
    serde_json::to_string(value).map_err(js_error)
}

#[wasm_bindgen(js_name = printerNozzleCount)]
pub fn printer_nozzle_count(config: &str, types: &str) -> Result<String, JsValue> {
    let printer = NozzleCountPrinter::from_config_json(config).map_err(js_error)?;
    json(&printer.seeded_state(&volume_types(types)?))
}

#[wasm_bindgen(js_name = chooseNozzleCount)]
pub fn choose_nozzle_count(dialog: &str, volume_type: &str, count: i32) -> Result<String, JsValue> {
    let mut dialog: NozzleCountDialog = serde_json::from_str(dialog).map_err(js_error)?;
    let volume_type =
        serde_json::from_value(serde_json::Value::from(volume_type)).map_err(js_error)?;
    dialog.choose(volume_type, count);
    json(&dialog)
}

#[wasm_bindgen]
impl PlaterSession {
    #[wasm_bindgen(js_name = seedNozzleStats)]
    pub fn seed_nozzle_stats(
        &mut self,
        config: Option<String>,
        types: &str,
    ) -> Result<String, JsValue> {
        let printer = config
            .as_deref()
            .map(NozzleCountPrinter::from_config_json)
            .transpose()
            .map_err(js_error)?;
        json(
            &self
                .session
                .seed_nozzle_stats(printer, &volume_types(types)?),
        )
    }

    #[wasm_bindgen(js_name = inheritNozzleStats)]
    pub fn inherit_nozzle_stats(&mut self, previous: &PlaterSession) {
        self.session.inherit_nozzle_stats(&previous.session);
    }

    #[wasm_bindgen(js_name = nozzleCountState)]
    pub fn nozzle_count_state(&self, types: &str) -> Result<String, JsValue> {
        json(&self.session.nozzle_count_state(&volume_types(types)?))
    }

    #[wasm_bindgen(js_name = nozzleCountDialog)]
    pub fn nozzle_count_dialog(&self, extruder: usize, types: &str) -> Result<String, JsValue> {
        json(
            &self
                .session
                .nozzle_count_dialog(extruder, &volume_types(types)?),
        )
    }

    #[wasm_bindgen(js_name = setNozzleCounts)]
    pub fn set_nozzle_counts(&mut self, dialog: &str, types: &str) -> Result<String, JsValue> {
        let dialog: NozzleCountDialog = serde_json::from_str(dialog).map_err(js_error)?;
        json(
            &self
                .session
                .set_nozzle_counts(&dialog, &volume_types(types)?),
        )
    }

    #[wasm_bindgen(js_name = switchNozzleVolume)]
    pub fn switch_nozzle_volume(
        &mut self,
        extruder: usize,
        types: &str,
        recalculate: bool,
    ) -> Result<String, JsValue> {
        json(
            &self
                .session
                .switch_nozzle_volume(extruder, &volume_types(types)?, recalculate),
        )
    }
}
