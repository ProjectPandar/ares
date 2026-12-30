//! Split bindings for the plater session (`Plater::priv::split_object`,
//! `Plater.cpp:10987-11045`, and `ObjectList::split`, `GUI_ObjectList.cpp:3075-3130`).

use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

#[wasm_bindgen]
impl PlaterSession {
    /// Splits one object into its disconnected model components. `keep_z` is the Yes
    /// answer to the floating Auto-Drop question.
    #[wasm_bindgen(js_name = splitToObjects)]
    pub fn split_to_objects(
        &mut self,
        object: usize,
        keep_z: bool,
        keep_painting: Option<bool>,
    ) -> Result<(), JsValue> {
        self.session
            .split_to_objects_with_painting(object, keep_z, keep_painting.unwrap_or(false))
            .map_err(js_error)
    }

    /// The split-to-objects Auto Drop prompt condition (`Plater.cpp:11013-11021`).
    #[wasm_bindgen(js_name = wouldSplitLeaveFloatingParts)]
    pub fn would_split_leave_floating_parts(&mut self, object: usize) -> Result<bool, JsValue> {
        self.session
            .would_split_leave_floating_parts(object)
            .map_err(js_error)
    }

    /// Splits one volume into disconnected parts in its owning object.
    #[wasm_bindgen(js_name = splitToParts)]
    pub fn split_to_parts(
        &mut self,
        object: usize,
        volume: usize,
        keep_painting: Option<bool>,
    ) -> Result<(), JsValue> {
        self.session
            .split_to_parts_with_painting(object, volume, keep_painting.unwrap_or(false))
            .map_err(js_error)
    }
}
