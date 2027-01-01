use super::{PlaterSession, js_error};
use ares_core::texture_import::{PaintedMesh, TexturedMatchState};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl PlaterSession {
    /// Applies the coloured import result and returns `{applied, layout}`.
    #[wasm_bindgen(js_name = applyTexturedMeshImport)]
    pub fn apply_textured_mesh_import(
        &mut self,
        object_id: u32,
        painted_json: &str,
        state_json: &str,
    ) -> Result<String, JsValue> {
        let painted: PaintedMesh = serde_json::from_str(painted_json).map_err(js_error)?;
        let state: TexturedMatchState = serde_json::from_str(state_json).map_err(js_error)?;
        let applied = self
            .session
            .apply_textured_mesh_import(object_id, &painted, &state)
            .map_err(js_error)?;
        let layout = self.layout()?;
        let layout: serde_json::Value = serde_json::from_str(&layout).map_err(js_error)?;
        serde_json::to_string(&serde_json::json!({
            "applied": applied,
            "layout": layout,
        }))
        .map_err(js_error)
    }
}
