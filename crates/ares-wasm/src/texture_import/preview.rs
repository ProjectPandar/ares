//! Preview mesh arrays sent to the Import Model window.

use ares_core::texture_import::{
    PaintedMesh, TexturedMesh, decode_texture_rgba, original_face_colors,
};
use js_sys::{Float32Array, Int32Array, Object, Reflect, Uint8Array, Uint32Array};
use wasm_bindgen::prelude::*;

fn set(object: &Object, key: &str, value: &JsValue) {
    let _ = Reflect::set(object, &JsValue::from_str(key), value);
}

fn float32_array(values: &[f32]) -> JsValue {
    Float32Array::from(values).into()
}

fn uint8_array(values: &[u8]) -> JsValue {
    Uint8Array::from(values).into()
}

fn preview_face_uvs(mesh: &TexturedMesh) -> Vec<f32> {
    let mut values: Vec<f32> = Vec::with_capacity(mesh.indices.len() * 6);
    for (face_index, face) in mesh.indices.iter().enumerate() {
        for corner in 0..3 {
            let uv = if mesh.has_face_uvs() {
                mesh.uv_indices
                    .get(face_index)
                    .and_then(|indices| indices.get(corner))
                    .and_then(|&index| mesh.uv_coords.get(index as usize))
                    .copied()
                    .unwrap_or([0.0, 0.0])
            } else {
                face.get(corner)
                    .and_then(|&index| mesh.uvs.get(index as usize))
                    .copied()
                    .unwrap_or([0.0, 0.0])
            };
            values.extend_from_slice(&uv);
        }
    }
    values
}

pub(super) fn original_preview(mesh: &TexturedMesh) -> Result<Object, JsValue> {
    let object = Object::new();
    let positions: Vec<f32> = mesh.vertices.iter().flatten().copied().collect();
    let indices: Vec<u32> = mesh.indices.iter().flatten().copied().collect();
    let colors: Vec<u8> = original_face_colors(mesh)
        .unwrap_or_else(|| vec![[178, 178, 178]; mesh.indices.len()])
        .into_iter()
        .flatten()
        .collect();
    set(&object, "positions", &float32_array(&positions));
    set(
        &object,
        "indices",
        &Uint32Array::from(indices.as_slice()).into(),
    );
    set(&object, "colors", &uint8_array(&colors));
    if !mesh.textures.is_empty() {
        let textures = js_sys::Array::new();
        for image in &mesh.textures {
            let texture = Object::new();
            match decode_texture_rgba(image) {
                Some((width, height, pixels)) => {
                    set(&texture, "width", &JsValue::from_f64(width as f64));
                    set(&texture, "height", &JsValue::from_f64(height as f64));
                    set(&texture, "pixels", &uint8_array(&pixels));
                }
                None => {
                    set(&texture, "width", &0.into());
                    set(&texture, "height", &0.into());
                    set(&texture, "pixels", &Uint8Array::new_with_length(0).into());
                }
            }
            textures.push(&texture);
        }
        set(&object, "textures", &textures.into());
        set(&object, "uvs", &float32_array(&preview_face_uvs(mesh)));
        let has_mapping = !mesh.material_texture_map.is_empty();
        let mut face_ids = Vec::with_capacity(mesh.indices.len());
        for face_index in 0..mesh.indices.len() {
            let material = mesh.material_ids.get(face_index).copied().unwrap_or(-1);
            let texture_id = if has_mapping
                && material >= 0
                && (material as usize) < mesh.material_texture_map.len()
            {
                mesh.material_texture_map[material as usize]
            } else if !mesh.textures.is_empty() {
                0
            } else {
                -1
            };
            face_ids.push(texture_id);
        }
        set(
            &object,
            "faceTextureIds",
            &Int32Array::from(face_ids.as_slice()).into(),
        );
    }
    Ok(object)
}

pub(super) fn painted_preview(painted: &PaintedMesh) -> Object {
    let object = Object::new();
    let positions: Vec<f32> = painted.vertices.iter().flatten().copied().collect();
    let indices: Vec<u32> = painted.indices.iter().flatten().copied().collect();
    let colors: Vec<u8> = painted.face_colors.iter().flatten().copied().collect();
    set(&object, "positions", &float32_array(&positions));
    set(
        &object,
        "indices",
        &Uint32Array::from(indices.as_slice()).into(),
    );
    set(&object, "colors", &uint8_array(&colors));
    object
}
