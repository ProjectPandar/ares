use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

#[wasm_bindgen]
impl PlaterSession {
    /// Cut a volume's cap by the world plane `normal · x = offset`; JSON islands, world triangles and matrix.
    #[wasm_bindgen(js_name = sectionCut)]
    pub fn section_cut(
        &mut self,
        object: u32,
        instance: u32,
        volume: u32,
        normal: Vec<f64>,
        offset: f64,
    ) -> Result<String, JsValue> {
        let [nx, ny, nz] = match normal.as_slice() {
            [x, y, z] => [*x, *y, *z],
            _ => return Err(js_error("expected [nx, ny, nz]")),
        };
        self.session
            .section_cut(
                object as usize,
                instance as usize,
                volume as usize,
                [nx, ny, nz],
                offset,
            )
            .map_err(js_error)
    }
}
