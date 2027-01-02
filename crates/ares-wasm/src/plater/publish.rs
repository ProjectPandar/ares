use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

#[wasm_bindgen]
impl PlaterSession {
    /// Zero-based filament slots the Publish dialog offers (`PublishSettingsDialog.cpp:383-484`).
    #[wasm_bindgen(js_name = publishUsedFilamentSlots)]
    pub fn publish_used_filament_slots(&self) -> Result<String, JsValue> {
        let slots = ares_core::publish_used_filament_slots(self.session.project());
        serde_json::to_string(&slots).map_err(js_error)
    }
}
