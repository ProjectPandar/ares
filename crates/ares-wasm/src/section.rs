use wasm_bindgen::prelude::*;

use crate::slice_error_js;

/// Cap triangles of a closed mesh cut by the plane `normal · x = offset`, in mesh coordinates
/// (9 floats per triangle); cap normals face `normal`.
#[wasm_bindgen(js_name = sectionCaps)]
pub fn section_caps(
    positions: Vec<f32>,
    indices: Vec<u32>,
    normal_x: f64,
    normal_y: f64,
    normal_z: f64,
    offset: f64,
) -> Result<Vec<f32>, JsValue> {
    let vertices: Vec<[f32; 3]> = positions
        .chunks_exact(3)
        .map(|p| [p[0], p[1], p[2]])
        .collect();
    let triangles: Vec<[u32; 3]> = indices
        .chunks_exact(3)
        .map(|t| [t[0], t[1], t[2]])
        .collect();
    let caps = ares_core::cut_closed_mesh_with_plane(
        &vertices,
        &triangles,
        [normal_x, normal_y, normal_z],
        offset,
    )
    .map_err(slice_error_js)?;
    let mut out = Vec::with_capacity(caps.len() * 9);
    for tri in caps {
        for v in tri {
            out.extend_from_slice(&v);
        }
    }
    Ok(out)
}
