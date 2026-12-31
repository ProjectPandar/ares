//! Object menu Copy/Paste Process Settings (`GUI_ObjectList.cpp:1398-1494`).

use wasm_bindgen::prelude::*;

use ares_core::plater::ProcessSettingsTarget;

use super::{PlaterSession, js_error};

fn target(object: usize, volume: Option<usize>) -> ProcessSettingsTarget {
    match volume {
        Some(volume) => ProcessSettingsTarget::Volume { object, volume },
        None => ProcessSettingsTarget::Object { object },
    }
}

#[wasm_bindgen]
impl PlaterSession {
    #[wasm_bindgen(js_name = copyProcessSettings)]
    pub fn copy_process_settings(
        &mut self,
        object: usize,
        volume: Option<usize>,
    ) -> Result<bool, JsValue> {
        self.session
            .copy_process_settings(target(object, volume))
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = canPasteProcessSettings)]
    pub fn can_paste_process_settings(&self, object: usize, volume: Option<usize>) -> bool {
        self.session
            .can_paste_process_settings(&[target(object, volume)])
    }

    #[wasm_bindgen(js_name = pasteProcessSettings)]
    pub fn paste_process_settings(
        &mut self,
        object: usize,
        volume: Option<usize>,
    ) -> Result<bool, JsValue> {
        self.session
            .paste_process_settings(&[target(object, volume)])
            .map_err(js_error)
    }
}
