//! `Model.cpp:357-457`: the OBJ branches that build `Model::texture_mesh`
//! from per-vertex or per-material colours.

use super::{TexturedMesh, types::TextureImage};
use crate::{
    MtlLookup, SliceError,
    project::obj::{self, LoadedObj},
};

pub fn load_obj_textured_mesh(
    input: &[u8],
    filename: &str,
    resolve_mtl: &dyn Fn(&str, &str) -> MtlLookup,
) -> Result<Option<TexturedMesh>, SliceError> {
    load_obj_textured_mesh_with_resources(input, filename, resolve_mtl, &|_, _| None)
}

pub fn load_obj_textured_mesh_with_resources(
    input: &[u8],
    filename: &str,
    resolve_mtl: &dyn Fn(&str, &str) -> MtlLookup,
    resolve_texture: &dyn Fn(&str, &str) -> Option<Vec<u8>>,
) -> Result<Option<TexturedMesh>, SliceError> {
    let loaded = obj::load(input, filename, resolve_mtl)?;
    if loaded.info.has_uv_png {
        return Ok(textured_mesh_from_textured_obj(
            loaded,
            filename,
            resolve_texture,
        ));
    }
    Ok(textured_mesh_from_loaded(loaded))
}

fn textured_mesh_from_textured_obj(
    loaded: LoadedObj,
    filename: &str,
    resolve_texture: &dyn Fn(&str, &str) -> Option<Vec<u8>>,
) -> Option<TexturedMesh> {
    let info = loaded.info;
    let volume = loaded.volume;
    let mesh = volume.mesh();
    let vertices: Vec<[f32; 3]> = mesh
        .vertices()
        .iter()
        .map(|point| [point.x as f32, point.y as f32, point.z as f32])
        .collect();
    let indices = mesh.triangles().to_vec();
    let face_count = indices.len();
    if vertices.is_empty() || indices.is_empty() || !info.has_uv_png {
        return None;
    }
    let mut textured = TexturedMesh {
        vertices,
        indices,
        material_colors: info
            .materials
            .iter()
            .map(|material| [material.kd[0], material.kd[1], material.kd[2], material.tr])
            .collect(),
        material_texture_map: vec![-1; info.materials.len()],
        material_ids: info.material_ids,
        ..TexturedMesh::default()
    };
    if !info.uvs.is_empty() {
        let uv_face_count = info.uvs.len();
        textured.uv_coords.resize(uv_face_count * 3, [0.0, 0.0]);
        textured.uv_indices.resize(face_count, [0, 0, 0]);
        for fi in 0..face_count {
            if fi >= uv_face_count {
                continue;
            }
            let base = fi * 3;
            for corner in 0..3 {
                let uv = info.uvs[fi][corner];
                textured.uv_coords[base + corner] = [uv[0], 1.0 - uv[1]];
            }
            textured.uv_indices[fi] = [base as u32, (base + 1) as u32, (base + 2) as u32];
        }
    }
    let mut texture_by_name: std::collections::HashMap<String, usize> =
        std::collections::HashMap::new();
    for (material_index, material) in info.materials.iter().enumerate() {
        if material.map_kd.is_empty() {
            continue;
        }
        if let Some(&texture_index) = texture_by_name.get(&material.map_kd) {
            textured.material_texture_map[material_index] = texture_index as i32;
            continue;
        }
        let Some(data) = resolve_texture(filename, &material.map_kd) else {
            continue;
        };
        if data.is_empty() {
            continue;
        }
        let texture_index = textured.textures.len();
        textured.textures.push(TextureImage {
            width: -1,
            height: -1,
            channels: 0,
            data,
        });
        texture_by_name.insert(material.map_kd.clone(), texture_index);
        textured.material_texture_map[material_index] = texture_index as i32;
    }
    if textured.textures.is_empty() {
        return None;
    }
    Some(textured)
}

fn textured_mesh_from_loaded(loaded: LoadedObj) -> Option<TexturedMesh> {
    let info = loaded.info;
    if info.has_uv_png {
        return None;
    }
    let volume = loaded.volume;
    let mesh = volume.mesh();
    let vertices: Vec<[f32; 3]> = mesh
        .vertices()
        .iter()
        .map(|point| [point.x as f32, point.y as f32, point.z as f32])
        .collect();
    let indices = mesh.triangles().to_vec();
    let face_count = indices.len();
    let mut textured = TexturedMesh {
        vertices,
        indices,
        textures: Vec::<TextureImage>::new(),
        ..TexturedMesh::default()
    };
    if !info.vertex_colors.is_empty() {
        let mut face_colors = Vec::with_capacity(face_count);
        for face in &textured.indices {
            let [a, b, c] = [face[0] as usize, face[1] as usize, face[2] as usize];
            let mut color = [0u8; 3];
            for (channel, value) in color.iter_mut().enumerate() {
                let average = (info.vertex_colors[a][channel]
                    + info.vertex_colors[b][channel]
                    + info.vertex_colors[c][channel])
                    / 3.0_f32
                    * 255.0_f32;
                *value = average.clamp(0.0, 255.0) as u8;
            }
            face_colors.push(color);
        }
        textured.precomputed_face_colors = face_colors;
        textured.precomputed_vertex_colors = info.vertex_colors;
    } else if !info.face_colors.is_empty() {
        let mut face_colors = vec![[128u8; 3]; face_count];
        for (index, color) in face_colors.iter_mut().enumerate() {
            if let Some(source) = info.face_colors.get(index) {
                *color = [
                    (source[0] * 255.0_f32).clamp(0.0, 255.0) as u8,
                    (source[1] * 255.0_f32).clamp(0.0, 255.0) as u8,
                    (source[2] * 255.0_f32).clamp(0.0, 255.0) as u8,
                ];
            }
        }
        textured.precomputed_face_colors = face_colors;
    } else {
        return None;
    }
    Some(textured)
}

/// `Model.cpp:357-457`: the texture mesh the import dialog computes on, when
/// the model file carries vertex/material colours, a `map_Kd` texture or is
/// a GLB.
pub fn load_model_texture(
    input: &[u8],
    filename: &str,
    resolve_mtl: &dyn Fn(&str, &str) -> MtlLookup,
    resolve_texture: &dyn Fn(&str, &str) -> Option<Vec<u8>>,
) -> Result<Option<TexturedMesh>, SliceError> {
    let lower = filename.to_ascii_lowercase();
    let mesh = if lower.ends_with(".glb") {
        super::load_glb_textured_mesh(input)?
    } else if lower.ends_with(".obj") {
        let Some(mesh) =
            load_obj_textured_mesh_with_resources(input, filename, resolve_mtl, resolve_texture)?
        else {
            return Ok(None);
        };
        mesh
    } else {
        return Ok(None);
    };
    Ok(mesh.has_importable_texture().then_some(mesh))
}
