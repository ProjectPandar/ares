//! Object menu `Subdivision mesh (Lost color)` on a plater session.

use super::{PlaterSession, js_error};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl PlaterSession {
    /// Loop-subdivides the whole object (`volume` undefined) or one volume; returns the
    /// original error-notice text when a volume fails.
    #[wasm_bindgen(js_name = smoothMesh)]
    pub fn smooth_mesh(
        &mut self,
        object: u32,
        volume: Option<u32>,
        keep_painting: bool,
    ) -> Result<Option<String>, JsValue> {
        self.session
            .smooth_mesh(object, volume, keep_painting)
            .map_err(js_error)
    }
}
