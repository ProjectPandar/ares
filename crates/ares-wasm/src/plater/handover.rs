use std::collections::BTreeMap;

use ares_core::{SliceError, WindowSliceSnapshot};
use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};
use crate::VertexBuffers;
use crate::handover::SliceHandOver;

impl PlaterSession {
    /// Takes plate `plate`'s preview input and window slice snapshot out of this session,
    /// ready to be transferred to the main engine.
    pub fn take_slice_hand_over_data(&mut self, plate: u32) -> Result<SliceHandOver, SliceError> {
        let preview = self
            .hand_over
            .as_mut()
            .and_then(|previews| previews.remove(&plate))
            .ok_or_else(|| {
                SliceError::InvalidInput(format!("plate {plate} has no captured slice preview"))
            })?;
        let snapshot = self.session.take_window_slice(plate).ok_or_else(|| {
            SliceError::InvalidInput(format!("plate {plate} has no slice snapshot"))
        })?;
        let snapshot = snapshot.to_handover_bytes()?;
        Ok(SliceHandOver { preview, snapshot })
    }

    /// Stores plate `plate`'s snapshot in this main session and loads its preview input into
    /// a new `VertexBuffers`, as an ordinary slice of this session would.
    pub fn accept_slice_hand_over_data(
        &mut self,
        plate: u32,
        handover: &SliceHandOver,
    ) -> Result<VertexBuffers, SliceError> {
        let snapshot = WindowSliceSnapshot::from_handover_bytes(&handover.snapshot)?;
        let vertices = VertexBuffers::from_handover(&handover.preview)?;
        self.session.store_window_slice(plate, snapshot);
        Ok(vertices)
    }
}

#[wasm_bindgen]
impl PlaterSession {
    /// The loaded file's name, for a helper engine that opens the session's saved project.
    #[wasm_bindgen(js_name = sourceFilename)]
    pub fn source_filename(&self) -> String {
        self.filename.clone()
    }

    /// Helper sessions call this before slicing so the next successful slice retains its
    /// preview input for `takeSliceHandOver`.
    #[wasm_bindgen(js_name = enableSliceHandOver)]
    pub fn enable_slice_hand_over(&mut self) {
        self.hand_over.get_or_insert_with(BTreeMap::new);
    }

    /// Transfers plate `plate`'s preview input and snapshot to the main engine as a plain
    /// object whose typed-array buffers are transferable.
    #[wasm_bindgen(js_name = takeSliceHandOver)]
    pub fn take_slice_hand_over(&mut self, plate: u32) -> Result<JsValue, JsValue> {
        let handover = self.take_slice_hand_over_data(plate).map_err(js_error)?;
        handover.to_js()
    }

    /// Accepts a hand-over from `takeSliceHandOver` and returns the preview `VertexBuffers`.
    #[wasm_bindgen(js_name = acceptSliceHandOver)]
    pub fn accept_slice_hand_over(
        &mut self,
        plate: u32,
        handover: JsValue,
    ) -> Result<VertexBuffers, JsValue> {
        let handover = SliceHandOver::from_js(&handover)?;
        self.accept_slice_hand_over_data(plate, &handover)
            .map_err(js_error)
    }
}
