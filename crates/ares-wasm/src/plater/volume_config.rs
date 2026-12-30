//! Part config edits (`TabPrintPart`, Tab.cpp:4350-4360) at the wasm boundary.

use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

#[wasm_bindgen]
impl PlaterSession {
    #[wasm_bindgen(js_name = setVolumeOption)]
    pub fn set_volume_option(
        &mut self,
        object: usize,
        volume: usize,
        key: &str,
        value: Option<String>,
    ) -> Result<(), JsValue> {
        self.session
            .set_volume_option(object, volume, key, value.as_deref())
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = resetVolumeOptions)]
    pub fn reset_volume_options(&mut self, object: usize, volume: usize) -> Result<(), JsValue> {
        self.session
            .reset_volume_options(object, volume)
            .map_err(js_error)
    }
}
