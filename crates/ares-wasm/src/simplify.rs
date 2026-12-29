//! Detached Simplify Model mesh collapse (`GLGizmoSimplify::process`): the browser's short-lived
//! worker instantiates this WASM module and calls `simplifyMesh` directly, keeping the plater and
//! slicer worker free and cancellable by terminating the worker.

use ares_core::{IndexedTriangleSet, SliceError, its_quadric_edge_collapse};
use wasm_bindgen::prelude::*;

/// The simplified local mesh and the last collapsed error, returned to the web worker.
#[wasm_bindgen]
pub struct SimplifiedMeshData {
    vertices: Vec<f32>,
    indices: Vec<u32>,
    max_error: f32,
}

#[wasm_bindgen]
impl SimplifiedMeshData {
    #[wasm_bindgen(js_name = takeVertices)]
    pub fn take_vertices(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.vertices)
    }

    #[wasm_bindgen(js_name = takeIndices)]
    pub fn take_indices(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.indices)
    }

    #[wasm_bindgen(js_name = maxError)]
    pub fn max_error(&self) -> f32 {
        self.max_error
    }
}

type MeshArrays = (Vec<[f32; 3]>, Vec<[u32; 3]>);

pub(crate) fn mesh_from_arrays(
    vertices: Vec<f32>,
    indices: Vec<u32>,
) -> Result<MeshArrays, SliceError> {
    if !vertices.len().is_multiple_of(3) || !indices.len().is_multiple_of(3) {
        return Err(SliceError::InvalidInput(
            "mesh vertex and triangle arrays must be divisible by three".into(),
        ));
    }
    let vertices = vertices.as_chunks::<3>().0.to_vec();
    let triangles = indices.as_chunks::<3>().0.to_vec();
    Ok((vertices, triangles))
}

/// Runs `its_quadric_edge_collapse` on a flat local mesh; progress reports 0..100 to the callback.
#[wasm_bindgen(js_name = simplifyMesh)]
pub fn simplify_mesh(
    vertices: Vec<f32>,
    indices: Vec<u32>,
    triangle_count: u32,
    max_error: f32,
    on_progress: Option<js_sys::Function>,
) -> Result<SimplifiedMeshData, JsValue> {
    let (vertices, indices) = mesh_from_arrays(vertices, indices).map_err(crate::slice_error_js)?;
    let mut mesh = IndexedTriangleSet { vertices, indices };
    let mut error = max_error;
    let progress = |percent: i32| {
        if let Some(callback) = &on_progress {
            let _ = callback.call1(&JsValue::NULL, &JsValue::from_f64(f64::from(percent)));
        }
    };
    its_quadric_edge_collapse(
        &mut mesh,
        triangle_count,
        Some(&mut error),
        || Ok::<(), ()>(()),
        progress,
    )
    .map_err(|()| JsValue::from_str("simplify mesh failed"))?;
    Ok(SimplifiedMeshData {
        vertices: mesh.vertices.into_iter().flatten().collect(),
        indices: mesh.indices.into_iter().flatten().collect(),
        max_error: error,
    })
}
