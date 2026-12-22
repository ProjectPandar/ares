use wasm_bindgen::prelude::*;

use super::{PlaterSession, SettingsJson, js_error};

fn count_u32(count: usize) -> Result<u32, JsValue> {
    u32::try_from(count).map_err(|_| js_error(format!("fill bed added too many entries: {count}")))
}

#[wasm_bindgen]
impl PlaterSession {
    /// `Plater::fill_bed_with_copies` (`Plater.cpp:19417-19424`): appends copies of
    /// the selected object to fill the current plate and returns their count.
    #[wasm_bindgen(js_name = fillBedWithCopies)]
    pub fn fill_bed_with_copies(
        &mut self,
        object: usize,
        instance: usize,
        settings_json: &str,
    ) -> Result<u32, JsValue> {
        let settings = SettingsJson::parse(settings_json)?;
        let added = self
            .session
            .fill_bed_with_copies((object, instance), settings)
            .map_err(js_error)?;
        count_u32(added)
    }

    /// `Plater::fill_bed_with_instances` (`Plater.cpp:19426-19433`): appends instances
    /// of the selected object to fill the current plate and returns their count.
    #[wasm_bindgen(js_name = fillBedWithInstances)]
    pub fn fill_bed_with_instances(
        &mut self,
        object: usize,
        instance: usize,
        settings_json: &str,
    ) -> Result<u32, JsValue> {
        let settings = SettingsJson::parse(settings_json)?;
        let added = self
            .session
            .fill_bed_with_instances((object, instance), settings)
            .map_err(js_error)?;
        count_u32(added)
    }
}
