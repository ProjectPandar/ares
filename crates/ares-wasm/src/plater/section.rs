use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

#[wasm_bindgen]
impl PlaterSession {
    /// Whole-session section caps: first float is the world plane offset, then all cap triangles.
    #[wasm_bindgen(js_name = sectionCaps)]
    pub fn section_caps(&mut self, normal: Vec<f64>, ratio: f64) -> Result<Vec<f32>, JsValue> {
        let [nx, ny, nz] = match normal.as_slice() {
            [x, y, z] => [*x, *y, *z],
            _ => return Err(js_error("expected [nx, ny, nz]")),
        };
        self.session
            .section_caps([nx, ny, nz], ratio)
            .map_err(js_error)
    }
}
