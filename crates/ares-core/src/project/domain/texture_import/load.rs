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
    let loaded = obj::load(input, filename, resolve_mtl)?;
    Ok(textured_mesh_from_loaded(loaded))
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
    } else if !info.face_colors.is_empty() && !info.has_uv_png {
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
