use ares_core::{ProjectPrimeVolumeMode, PurgeModePrinter};
use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

#[wasm_bindgen(js_name = printerPurgeMode)]
pub fn printer_purge_mode(config: &str) -> Result<String, JsValue> {
    let printer = PurgeModePrinter::from_config_json(config).map_err(js_error)?;
    serde_json::to_string(&printer.resolve(ProjectPrimeVolumeMode::Default)).map_err(js_error)
}

#[wasm_bindgen]
impl PlaterSession {
    #[wasm_bindgen(js_name = purgeMode)]
    pub fn purge_mode(&self) -> String {
        self.session.purge_mode().as_str().to_owned()
    }

    #[wasm_bindgen(js_name = setPurgeMode)]
    pub fn set_purge_mode(&mut self, mode: String) -> Result<bool, JsValue> {
        let mode: ProjectPrimeVolumeMode =
            serde::Deserialize::deserialize(serde::de::value::StringDeserializer::<
                serde::de::value::Error,
            >::new(mode))
            .map_err(js_error)?;
        Ok(self.session.set_purge_mode(mode))
    }

    #[wasm_bindgen(js_name = syncPurgeMode)]
    pub fn sync_purge_mode(&mut self, config: Option<String>) -> Result<String, JsValue> {
        let printer = config
            .as_deref()
            .map(PurgeModePrinter::from_config_json)
            .transpose()
            .map_err(js_error)?;
        serde_json::to_string(&self.session.sync_purge_mode(printer)).map_err(js_error)
    }

    #[wasm_bindgen(js_name = inheritPurgeMode)]
    pub fn inherit_purge_mode(&mut self, previous: &PlaterSession) {
        self.session.inherit_purge_mode(&previous.session);
    }
}
