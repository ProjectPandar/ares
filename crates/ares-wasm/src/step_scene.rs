//! STEP scene from the lazy STEP module's solid meshes (ARD-0143).

use wasm_bindgen::prelude::*;

use crate::SceneData;
use crate::scene::cad_scene;

#[wasm_bindgen(js_name = loadStepScene)]
pub fn load_step_scene(
    names_json: String,
    points: Vec<f64>,
    triangle_counts: Vec<u32>,
    filename: String,
) -> Result<SceneData, JsValue> {
    let meshes = ares_core::step_meshes_from_parts(&names_json, &points, &triangle_counts)
        .map_err(crate::plater::js_error)?;
    let project = ares_core::load_step_project_from_meshes(meshes, ares_core::leaf_name(&filename))
        .and_then(|project| cad_scene(&project, "step"))
        .map_err(crate::plater::js_error)?;
    Ok(project)
}
