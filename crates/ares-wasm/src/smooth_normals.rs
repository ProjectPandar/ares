//! `its_smooth_corner_normals` for the web viewport's smooth-normals preference.

use wasm_bindgen::prelude::*;

/// Computes the per-corner normals of one local mesh (`TriangleMesh.cpp:1634`).
#[wasm_bindgen(js_name = smoothCornerNormals)]
pub fn smooth_corner_normals(
    vertices: Vec<f32>,
    indices: Vec<u32>,
    threshold_degrees: f32,
) -> Result<Vec<f32>, JsValue> {
    let (vertices, triangles) =
        crate::simplify::mesh_from_arrays(vertices, indices).map_err(crate::slice_error_js)?;
    Ok(
        ares_core::its_smooth_corner_normals(&vertices, &triangles, f64::from(threshold_degrees))
            .into_iter()
            .flatten()
            .collect(),
    )
}
