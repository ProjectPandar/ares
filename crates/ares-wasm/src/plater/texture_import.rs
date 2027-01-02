use super::{PlaterSession, js_error};
use crate::texture_import::TextureImportHandle;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl PlaterSession {
    /// Applies the handle's painted mesh and compacted mapping and returns
    /// `{applied, layout}`.
    #[wasm_bindgen(js_name = applyTexturedMeshImport)]
    pub fn apply_textured_mesh_import(
        &mut self,
        object_id: u32,
        handle: &TextureImportHandle,
    ) -> Result<String, JsValue> {
        let (painted, state) = handle
            .parts()
            .ok_or_else(|| js_error("No painted mesh to match."))?;
        let applied = self
            .session
            .apply_textured_mesh_import(object_id, painted, state)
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
