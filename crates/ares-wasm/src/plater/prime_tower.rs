use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

#[wasm_bindgen]
impl PlaterSession {
    /// Prime tower previews of every plate (`PlaterSession::prime_tower_previews`), as JSON.
    #[wasm_bindgen(js_name = primeTowerPreviews)]
    pub fn prime_tower_previews(&self) -> Result<String, JsValue> {
        let previews = self.session.prime_tower_previews().map_err(js_error)?;
        serde_json::to_string(&previews).map_err(|error| JsValue::from_str(&error.to_string()))
    }
}
