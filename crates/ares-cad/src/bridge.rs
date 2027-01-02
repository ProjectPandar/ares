use js_sys::Array;
use wasm_bindgen::prelude::*;

use crate::cad::CadImportOptions;
use crate::step;

#[wasm_bindgen]
pub struct StepGeometry {
    names: Array,
    points: Vec<f64>,
    triangle_counts: Vec<u32>,
}

#[wasm_bindgen]
impl StepGeometry {
    #[wasm_bindgen(getter)]
    pub fn names(&self) -> Array {
        self.names.clone()
    }

    #[wasm_bindgen(js_name = takePoints)]
    pub fn take_points(&mut self) -> Vec<f64> {
        std::mem::take(&mut self.points)
    }

    #[wasm_bindgen(js_name = takeTriangleCounts)]
    pub fn take_triangle_counts(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.triangle_counts)
    }
}

fn options(linear: Option<f64>, angle: Option<f64>, split: bool) -> CadImportOptions {
    let defaults = CadImportOptions::default();
    CadImportOptions {
        linear_deflection: linear.unwrap_or(defaults.linear_deflection),
        angle_deflection: angle.unwrap_or(defaults.angle_deflection),
        split_compound: split,
    }
}

#[wasm_bindgen(js_name = readStep)]
pub fn read_step(
    input: Vec<u8>,
    linear: Option<f64>,
    angle: Option<f64>,
    split: bool,
) -> Result<StepGeometry, JsValue> {
    let meshes = step::load_step_meshes(&input, options(linear, angle, split))
        .map_err(|error| JsValue::from_str(&error.to_string()))?;
    let names = Array::new();
    let mut points = Vec::new();
    let mut triangle_counts = Vec::with_capacity(meshes.len());
    for mesh in meshes {
        names.push(&JsValue::from_str(&mesh.name));
        triangle_counts.push(mesh.triangles.len() as u32);
        points.reserve(mesh.triangles.len() * 9);
        for triangle in mesh.triangles {
            for vertex in triangle {
                points.extend_from_slice(&vertex);
            }
        }
    }
    Ok(StepGeometry {
        names,
        points,
        triangle_counts,
    })
}

#[wasm_bindgen(js_name = stepTriangleCount)]
pub fn step_triangle_count(
    input: Vec<u8>,
    linear: Option<f64>,
    angle: Option<f64>,
) -> Result<usize, JsValue> {
    step::step_triangle_count(&input, options(linear, angle, false))
        .map_err(|error| JsValue::from_str(&error.to_string()))
}
