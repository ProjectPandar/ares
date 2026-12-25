//! Assemble (`ObjectList::merge(true)`, `docs/architecture/web-plate-assemble.md`).

use wasm_bindgen::prelude::*;

use super::clipboard::selection_pairs;
use super::{PlaterSession, js_error};

#[wasm_bindgen]
impl PlaterSession {
    /// Merge the selected object rows and `(object, instance)` pairs into one `Assembly`.
    #[wasm_bindgen(js_name = assemble)]
    pub fn assemble(&mut self, objects: Vec<usize>, instances: Vec<usize>) -> Result<(), JsValue> {
        let instances = selection_pairs(instances)?;
        self.session
            .assemble(&objects, &instances)
            .map_err(js_error)
    }
}
