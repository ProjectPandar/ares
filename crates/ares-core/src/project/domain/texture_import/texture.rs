//! Texture sampling (`TexturePainting.cpp:36-366`, `TextureToColor.cpp:200-560`):
//! PNG decode, linear subdivision with UVs, seven-point sampling, then the
//! generic cluster/smooth route.

use std::collections::HashMap;

use super::{
    PaintedMesh, TextureComputeOutcome, TextureImage, TexturePaintingSettings, TexturedMesh,
    generic::{extract_painted_mesh, repair_cluster_smooth},
    png::{decode_colored_png, is_png},
};
use crate::SliceError;

const GAUSS_TRI_BARY: [[f32; 3]; 7] = [
    [1.0 / 3.0, 1.0 / 3.0, 1.0 / 3.0],
    [0.05971587, 0.47014206, 0.47014206],
    [0.47014206, 0.05971587, 0.47014206],
    [0.47014206, 0.47014206, 0.05971587],
    [0.797427, 0.10128651, 0.10128651],
    [0.10128651, 0.797427, 0.10128651],
    [0.10128651, 0.10128651, 0.797427],
];
const GAUSS_TRI_WEIGHT: [f32; 7] = [
    0.225, 0.13239415, 0.13239415, 0.13239415, 0.12593918, 0.12593918, 0.12593918,
];

struct DecodedTexture {
    width: usize,
    height: usize,
    bgr: Vec<u8>,
}

fn decode_texture_image(image: &TextureImage) -> Option<DecodedTexture> {
    if image.data.is_empty() {
        return None;
    }
    if image.width <= 0 || image.height <= 0 {
        return decode_encoded_png(&image.data);
    }
    let width = image.width as usize;
    let height = image.height as usize;
    let channels = image.channels as usize;
    if !matches!(channels, 3 | 4) || image.data.len() != width * height * channels {
        return None;
    }
    let mut bgr = vec![0u8; width * height * 3];
    for (pixel, output) in image
        .data
        .chunks_exact(channels)
        .zip(bgr.as_chunks_mut::<3>().0)
    {
        output[0] = pixel[2];
        output[1] = pixel[1];
        output[2] = pixel[0];
    }
    Some(DecodedTexture { width, height, bgr })
}

fn decode_encoded_png(bytes: &[u8]) -> Option<DecodedTexture> {
    if !is_png(bytes) {
        return None;
    }
    let decoded = decode_colored_png(bytes)?;
    let width = decoded.cols;
    let height = decoded.rows;
    let channels = decoded.bytes_per_pixel as usize;
    if width == 0 || height == 0 || !matches!(channels, 3 | 4) {
        return None;
    }
    if decoded.buf.len() != width * height * channels {
        return None;
    }
    let mut bgr = vec![0u8; width * height * 3];
    for y in 0..height {
        let source_row = height - 1 - y;
        for x in 0..width {
            let source = (source_row * width + x) * channels;
            let target = (y * width + x) * 3;
            bgr[target] = decoded.buf[source + 2];
            bgr[target + 1] = decoded.buf[source + 1];
            bgr[target + 2] = decoded.buf[source];
        }
    }
    Some(DecodedTexture { width, height, bgr })
}

fn get_pixel_color(u: f32, v: f32, texture: &DecodedTexture) -> [u8; 3] {
    let u = u - u.floor();
    let v = v - v.floor();
    let fx = u * (texture.width as f32 - 1.0);
    let fy = v * (texture.height as f32 - 1.0);
    let x0 = (fx as i32).clamp(0, texture.width as i32 - 1) as usize;
    let y0 = (fy as i32).clamp(0, texture.height as i32 - 1) as usize;
    let x1 = (x0 + 1).min(texture.width - 1);
    let y1 = (y0 + 1).min(texture.height - 1);
    let wx = fx - x0 as f32;
    let wy = fy - y0 as f32;
    let sample = |row: usize, col: usize| -> [f32; 3] {
        let index = (row * texture.width + col) * 3;
        [
            f32::from(texture.bgr[index + 2]),
            f32::from(texture.bgr[index + 1]),
            f32::from(texture.bgr[index]),
        ]
    };
    let c00 = sample(y0, x0);
    let c10 = sample(y0, x1);
    let c01 = sample(y1, x0);
    let c11 = sample(y1, x1);
    [0, 1, 2].map(|channel| {
        let top = c00[channel] * (1.0 - wx) + c10[channel] * wx;
        let bottom = c01[channel] * (1.0 - wx) + c11[channel] * wx;
        (top * (1.0 - wy) + bottom * wy).clamp(0.0, 255.0) as u8
    })
}

fn sample_face_color(uvs: &[[f32; 2]; 3], texture: &DecodedTexture) -> [u8; 3] {
    let mut r = 0.0f32;
    let mut g = 0.0f32;
    let mut b = 0.0f32;
    for (bary, weight) in GAUSS_TRI_BARY.iter().zip(GAUSS_TRI_WEIGHT) {
        let u = bary[0] * uvs[0][0] + bary[1] * uvs[1][0] + bary[2] * uvs[2][0];
        let v = bary[0] * uvs[0][1] + bary[1] * uvs[1][1] + bary[2] * uvs[2][1];
        let color = get_pixel_color(u, v, texture);
        r += weight * f32::from(color[0]);
        g += weight * f32::from(color[1]);
        b += weight * f32::from(color[2]);
    }
    [
        r.clamp(0.0, 255.0) as u8,
        g.clamp(0.0, 255.0) as u8,
        b.clamp(0.0, 255.0) as u8,
    ]
}

fn edge_key(a: usize, b: usize) -> u64 {
    if a < b {
        ((a as u64) << 32) | b as u64
    } else {
        ((b as u64) << 32) | a as u64
    }
}

fn weld_vertices(
    vertices: &mut Vec<[f32; 3]>,
    faces: &mut Vec<[u32; 3]>,
    uvs: &mut Vec<[[f32; 2]; 3]>,
) {
    let mut unique: Vec<[f32; 3]> = Vec::new();
    let mut remap = vec![usize::MAX; vertices.len()];
    for (index, vertex) in vertices.iter().enumerate() {
        remap[index] = match unique.iter().position(|candidate| candidate == vertex) {
            Some(position) => position,
            None => {
                unique.push(*vertex);
                unique.len() - 1
            }
        };
    }
    let mut welded_faces = Vec::with_capacity(faces.len());
    let mut welded_uvs = Vec::with_capacity(uvs.len());
    for (index, face) in faces.iter().enumerate() {
        let mapped = [
            remap[face[0] as usize] as u32,
            remap[face[1] as usize] as u32,
            remap[face[2] as usize] as u32,
        ];
        if mapped[0] == mapped[1] || mapped[1] == mapped[2] || mapped[2] == mapped[0] {
            continue;
        }
        welded_faces.push(mapped);
        if let Some(face_uv) = uvs.get(index) {
            welded_uvs.push(*face_uv);
        }
    }
    *vertices = unique;
    *faces = welded_faces;
    *uvs = welded_uvs;
}

fn linear_subdivision(
    vertices: &mut Vec<[f32; 3]>,
    faces: &mut Vec<[u32; 3]>,
    uvs: &mut Vec<[[f32; 2]; 3]>,
) {
    let original_vertices = std::mem::take(vertices);
    let original_faces = std::mem::take(faces);
    let original_uvs = std::mem::take(uvs);
    let mut sub_vertices = original_vertices.clone();
    sub_vertices.reserve(original_vertices.len() + original_faces.len() * 3);
    let mut edge_to_vertex: HashMap<u64, usize> =
        HashMap::with_capacity(original_faces.len() * 3 / 2);
    for face in &original_faces {
        for edge in 0..3 {
            let a = face[edge] as usize;
            let b = face[(edge + 1) % 3] as usize;
            let key = edge_key(a, b);
            if edge_to_vertex.contains_key(&key) {
                continue;
            }
            let pa = original_vertices[a];
            let pb = original_vertices[b];
            let index = sub_vertices.len();
            sub_vertices.push([
                (pa[0] + pb[0]) * 0.5_f32,
                (pa[1] + pb[1]) * 0.5_f32,
                (pa[2] + pb[2]) * 0.5_f32,
            ]);
            edge_to_vertex.insert(key, index);
        }
    }
    let count = original_faces.len();
    let mut sub_faces = vec![[0u32; 3]; count * 4];
    let mut sub_uvs = vec![[[0.0f32; 2]; 3]; count * 4];
    for (fid, face) in original_faces.iter().enumerate() {
        let base = fid * 4;
        let v0 = face[0] as usize;
        let v1 = face[1] as usize;
        let v2 = face[2] as usize;
        let e01 = edge_to_vertex[&edge_key(v0, v1)];
        let e12 = edge_to_vertex[&edge_key(v1, v2)];
        let e20 = edge_to_vertex[&edge_key(v2, v0)];
        let uv0 = original_uvs[fid][0];
        let uv1 = original_uvs[fid][1];
        let uv2 = original_uvs[fid][2];
        let uv_e01 = [(uv0[0] + uv1[0]) * 0.5_f32, (uv0[1] + uv1[1]) * 0.5_f32];
        let uv_e12 = [(uv1[0] + uv2[0]) * 0.5_f32, (uv1[1] + uv2[1]) * 0.5_f32];
        let uv_e20 = [(uv2[0] + uv0[0]) * 0.5_f32, (uv2[1] + uv0[1]) * 0.5_f32];
        sub_faces[base] = [v0 as u32, e01 as u32, e20 as u32];
        sub_uvs[base] = [uv0, uv_e01, uv_e20];
        sub_faces[base + 1] = [e01 as u32, v1 as u32, e12 as u32];
        sub_uvs[base + 1] = [uv_e01, uv1, uv_e12];
        sub_faces[base + 2] = [e01 as u32, e12 as u32, e20 as u32];
        sub_uvs[base + 2] = [uv_e01, uv_e12, uv_e20];
        sub_faces[base + 3] = [e20 as u32, e12 as u32, v2 as u32];
        sub_uvs[base + 3] = [uv_e20, uv_e12, uv2];
    }
    *vertices = sub_vertices;
    *faces = sub_faces;
    *uvs = sub_uvs;
}

fn face_uvs(mesh: &TexturedMesh) -> Vec<[[f32; 2]; 3]> {
    mesh.indices
        .iter()
        .enumerate()
        .map(|(fi, face)| {
            std::array::from_fn(|corner| {
                if mesh.has_face_uvs() {
                    let index = mesh.uv_indices[fi][corner] as usize;
                    mesh.uv_coords.get(index).copied().unwrap_or([0.0, 0.0])
                } else {
                    let index = face[corner] as usize;
                    mesh.uvs.get(index).copied().unwrap_or([0.0, 0.0])
                }
            })
        })
        .collect()
}

pub fn texture_to_painting(
    mesh: &TexturedMesh,
    settings: &TexturePaintingSettings,
) -> Result<PaintedMesh, SliceError> {
    match texture_to_painting_with_cancel(mesh, settings, &|| false)? {
        TextureComputeOutcome::Painted(painted) => Ok(painted),
        TextureComputeOutcome::NeedsRepair => {
            Err(SliceError::InvalidInput("Mesh repair is required.".into()))
        }
    }
}

pub(super) fn texture_to_painting_with_cancel(
    mesh: &TexturedMesh,
    settings: &TexturePaintingSettings,
    cancelled: &dyn Fn() -> bool,
) -> Result<TextureComputeOutcome, SliceError> {
    if cancelled() {
        return Err(SliceError::Canceled);
    }
    if mesh.vertices.is_empty() || mesh.indices.is_empty() || mesh.textures.is_empty() {
        return Err(SliceError::InvalidInput(
            "Texture import has no texture.".into(),
        ));
    }
    let mut vertices = mesh.vertices.clone();
    let mut faces = mesh.indices.clone();
    let mut uvs = face_uvs(mesh);
    if settings.mesh_repair_decision == super::MeshRepairDecision::RepairAndImport {
        weld_vertices(&mut vertices, &mut faces, &mut uvs);
    }
    if crate::mesh_slicer::open_edges_from_neighbors(&crate::mesh_slicer::opposite_face_neighbors(
        &faces,
    )) != 0
    {
        match settings.mesh_repair_decision {
            super::MeshRepairDecision::Ask => return Ok(TextureComputeOutcome::NeedsRepair),
            super::MeshRepairDecision::RepairAndImport => {
                return Err(SliceError::InvalidInput(
                    "Mesh repair is not available yet.".into(),
                ));
            }
            super::MeshRepairDecision::ImportWithoutRepair => {}
        }
    }
    let texture = decode_texture_image(&mesh.textures[0])
        .ok_or_else(|| SliceError::InvalidInput("The texture could not be decoded.".into()))?;
    if settings.oversampling_iters > 0 {
        for _ in 0..settings.oversampling_iters {
            if cancelled() {
                return Err(SliceError::Canceled);
            }
            if (faces.len() * 4) as f64 >= settings.oversampling_max_face_count as f64 {
                break;
            }
            linear_subdivision(&mut vertices, &mut faces, &mut uvs);
        }
    } else {
        while faces.len() < settings.oversampling_min_face_count {
            if cancelled() {
                return Err(SliceError::Canceled);
            }
            linear_subdivision(&mut vertices, &mut faces, &mut uvs);
        }
    }
    let mut face_colors: Vec<[u8; 3]> = Vec::with_capacity(uvs.len());
    for (index, face_uv) in uvs.iter().enumerate() {
        if index % 256 == 0 && cancelled() {
            return Err(SliceError::Canceled);
        }
        face_colors.push(sample_face_color(face_uv, &texture));
    }
    if cancelled() {
        return Err(SliceError::Canceled);
    }
    let colors = repair_cluster_smooth(&mut vertices, &faces, &mut face_colors, settings)
        .ok_or_else(|| SliceError::InvalidInput("Texture color clustering failed.".into()))?;
    if cancelled() {
        return Err(SliceError::Canceled);
    }
    Ok(TextureComputeOutcome::Painted(extract_painted_mesh(
        vertices, faces, colors,
    )))
}

/// Decoded RGB pixels for the preview texture, row-major.
pub fn decode_texture_rgb(image: &TextureImage) -> Option<(usize, usize, Vec<u8>)> {
    let decoded = decode_texture_image(image)?;
    let count = decoded.width * decoded.height;
    if decoded.bgr.len() != count * 3 {
        return None;
    }
    let mut rgb = vec![0u8; count * 3];
    for (pixel, output) in decoded
        .bgr
        .as_chunks::<3>()
        .0
        .iter()
        .zip(rgb.as_chunks_mut::<3>().0)
    {
        output[0] = pixel[2];
        output[1] = pixel[1];
        output[2] = pixel[0];
    }
    Some((decoded.width, decoded.height, rgb))
}

/// Original face colours for the `Original` preview tab
/// (`TextureImportDialog.cpp:1790-1865`: precomputed colours or sampled textures).
pub fn original_face_colors(mesh: &TexturedMesh) -> Option<Vec<[u8; 3]>> {
    if !mesh.precomputed_face_colors.is_empty() {
        return Some(mesh.precomputed_face_colors.clone());
    }
    let uvs = face_uvs(mesh);
    let mut textures: HashMap<usize, Option<DecodedTexture>> = HashMap::new();
    let mut colors = Vec::with_capacity(mesh.indices.len());
    for (face_index, face_uv) in uvs.iter().enumerate() {
        let material = mesh.material_ids.get(face_index).copied().unwrap_or(0);
        let texture_index = usize::try_from(
            mesh.material_texture_map
                .get(material.max(0) as usize)
                .copied()
                .unwrap_or(-1),
        )
        .ok()
        .filter(|&index| index < mesh.textures.len());
        let Some(texture_index) = texture_index else {
            colors.push([255, 255, 255]);
            continue;
        };
        let texture = textures
            .entry(texture_index)
            .or_insert_with(|| decode_texture_image(&mesh.textures[texture_index]));
        let color = texture.as_ref().map_or([255, 255, 255], |decoded| {
            sample_face_color(face_uv, decoded)
        });
        colors.push(color);
    }
    Some(colors)
}
