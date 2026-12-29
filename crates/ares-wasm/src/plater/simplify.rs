//! Simplify Model apply on a plater session: the web worker computes the mesh separately and
//! hands its flat arrays to `resolve_simplified_mesh` in the main slicer worker.

use super::{PlaterSession, js_error};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl PlaterSession {
    /// Replaces the worked volume's mesh with a simplified mesh (object and volume scene ids).
    /// Clears all painting on the object's volumes and returns whether anything was painted.
    #[wasm_bindgen(js_name = applySimplifiedMesh)]
    pub fn apply_simplified_mesh(
        &mut self,
        object: u32,
        volume: u32,
        vertices: Vec<f32>,
        indices: Vec<u32>,
    ) -> Result<bool, JsValue> {
        let (vertices, triangles) =
            crate::simplify::mesh_from_arrays(vertices, indices).map_err(js_error)?;
        self.session
            .apply_simplified_mesh(object, volume, vertices, triangles)
            .map_err(js_error)
    }
}
