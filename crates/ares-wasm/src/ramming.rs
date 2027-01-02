//! The filament page's "Ramming customization" window (`WipeTowerDialog.cpp:65-236`).

use ares_core::{Ramming, RammingEdit};
use serde::Serialize;
use wasm_bindgen::prelude::*;

/// The edited state and what the window draws and stores for it.
#[derive(Serialize)]
struct RammingView {
    line: Vec<i32>,
    volume: f32,
    text: String,
    state: Ramming,
}

fn view(state: Ramming) -> Result<String, JsValue> {
    let view = RammingView {
        line: state.line(),
        volume: state.volume(),
        text: state.text(),
        state,
    };
    serde_json::to_string(&view).map_err(error)
}

fn error(error: serde_json::Error) -> JsValue {
    JsValue::from_str(&error.to_string())
}

#[wasm_bindgen(js_name = openRamming)]
pub fn open_ramming(parameters: &str) -> Result<String, JsValue> {
    view(Ramming::parse(parameters))
}

#[wasm_bindgen(js_name = editRamming)]
pub fn edit_ramming(state: &str, edit: &str) -> Result<String, JsValue> {
    let mut state: Ramming = serde_json::from_str(state).map_err(error)?;
    let edit: RammingEdit = serde_json::from_str(edit).map_err(error)?;
    state.edit(edit);
    view(state)
}
