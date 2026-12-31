use wasm_bindgen::prelude::*;

/// The four Publish dialog key lists (`PublishSettings.cpp:270-368`, `PublishSettingsDialog.cpp:2375-2387`).
#[wasm_bindgen(js_name = publishKeyLists)]
pub fn publish_key_lists() -> String {
    serde_json::to_string(&ares_core::publish_key_lists()).expect("publish key lists serialize")
}
