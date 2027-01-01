//! The vertex-colour route of `TextureToColor.cpp:387-585,969-1055`:
//! quantize the per-vertex colours and split only across cluster boundaries.

use std::collections::HashMap;

use super::{
    PaintedMesh, TexturePaintingSettings, TexturedMesh,
    color::{calc_nearest_color_id, cluster_adaptive_with, cluster_k_means},
};
use crate::SliceError;

pub type VertexClusterSplit = (Vec<[f32; 3]>, Vec<[u32; 3]>, Vec<[u8; 3]>);

pub fn quantize_vertex_colors(
    vertex_colors: &[[f32; 4]],
    settings: &TexturePaintingSettings,
) -> Option<(Vec<[u8; 3]>, Vec<usize>)> {
    if vertex_colors.is_empty() {
        return None;
    }
    let vertex_rgb: Vec<[u8; 3]> = vertex_colors
        .iter()
        .map(|color| {
            [
                (color[0] * 255.0_f32).clamp(0.0, 255.0) as u8,
                (color[1] * 255.0_f32).clamp(0.0, 255.0) as u8,
                (color[2] * 255.0_f32).clamp(0.0, 255.0) as u8,
            ]
        })
        .collect();
    let centers = if settings.target_colors_num == 0 {
        cluster_adaptive_with(
            &vertex_rgb,
            true,
            settings.max_color_distance,
            settings.max_cluster_k,
        )
    } else {
        cluster_k_means(&vertex_rgb, settings.target_colors_num, true)
    };
    if centers.is_empty() {
        return None;
    }
    let ids = vertex_rgb
        .iter()
        .map(|&color| calc_nearest_color_id(&centers, color))
        .collect();
    Some((centers, ids))
}

pub fn adaptive_split_by_vertex_clusters(
    vertices: &[[f32; 3]],
    faces: &[[u32; 3]],
    vertex_cluster_ids: &[usize],
    cluster_centers: &[[u8; 3]],
) -> Option<VertexClusterSplit> {
    if vertices.is_empty() || faces.is_empty() || cluster_centers.is_empty() {
        return None;
    }
    if vertex_cluster_ids.len() != vertices.len() || vertices.len() >= (1usize << 32) {
        return None;
    }
    let mut out_vertices = vertices.to_vec();
    let mut out_faces = Vec::with_capacity(faces.len() * 5);
    let mut out_face_colors = Vec::with_capacity(faces.len() * 5);
    let mut edge_to_mid: HashMap<u64, usize> = HashMap::with_capacity(faces.len() * 3 / 2);
    let edge_key = |a: usize, b: usize| -> u64 {
        if a < b {
            ((a as u64) << 32) | b as u64
        } else {
            ((b as u64) << 32) | a as u64
        }
    };
    let midpoint_of_edge = |out_vertices: &mut Vec<[f32; 3]>,
                            edge_to_mid: &mut HashMap<u64, usize>,
                            a: usize,
                            b: usize|
     -> usize {
        let key = edge_key(a, b);
        if let Some(&index) = edge_to_mid.get(&key) {
            return index;
        }
        let index = out_vertices.len();
        let pa = out_vertices[a];
        let pb = out_vertices[b];
        out_vertices.push([
            (pa[0] + pb[0]) * 0.5_f32,
            (pa[1] + pb[1]) * 0.5_f32,
            (pa[2] + pb[2]) * 0.5_f32,
        ]);
        edge_to_mid.insert(key, index);
        index
    };
    let append_interior_midpoint =
        |out_vertices: &mut Vec<[f32; 3]>, a: usize, b: usize| -> usize {
            let pa = out_vertices[a];
            let pb = out_vertices[b];
            let index = out_vertices.len();
            out_vertices.push([
                (pa[0] + pb[0]) * 0.5_f32,
                (pa[1] + pb[1]) * 0.5_f32,
                (pa[2] + pb[2]) * 0.5_f32,
            ]);
            index
        };
    let emit = |out_faces: &mut Vec<[u32; 3]>,
                out_face_colors: &mut Vec<[u8; 3]>,
                a: usize,
                b: usize,
                c: usize,
                cluster_id: usize| {
        out_faces.push([a as u32, b as u32, c as u32]);
        out_face_colors.push(cluster_centers[cluster_id]);
    };
    for face in faces {
        let v = [face[0] as usize, face[1] as usize, face[2] as usize];
        let c = [
            vertex_cluster_ids[v[0]],
            vertex_cluster_ids[v[1]],
            vertex_cluster_ids[v[2]],
        ];
        if c[0] == c[1] && c[1] == c[2] {
            emit(&mut out_faces, &mut out_face_colors, v[0], v[1], v[2], c[0]);
            continue;
        }
        let iso = if c[1] == c[2] {
            Some(0usize)
        } else if c[2] == c[0] {
            Some(1)
        } else if c[0] == c[1] {
            Some(2)
        } else {
            None
        };
        if let Some(i) = iso {
            let j = (i + 1) % 3;
            let k = (i + 2) % 3;
            let m_ij = midpoint_of_edge(&mut out_vertices, &mut edge_to_mid, v[i], v[j]);
            let m_ki = midpoint_of_edge(&mut out_vertices, &mut edge_to_mid, v[k], v[i]);
            emit(&mut out_faces, &mut out_face_colors, v[i], m_ij, m_ki, c[i]);
            emit(&mut out_faces, &mut out_face_colors, m_ij, v[j], m_ki, c[j]);
            emit(&mut out_faces, &mut out_face_colors, v[j], v[k], m_ki, c[j]);
            continue;
        }
        let m01 = midpoint_of_edge(&mut out_vertices, &mut edge_to_mid, v[0], v[1]);
        let m12 = midpoint_of_edge(&mut out_vertices, &mut edge_to_mid, v[1], v[2]);
        let m20 = midpoint_of_edge(&mut out_vertices, &mut edge_to_mid, v[2], v[0]);
        emit(&mut out_faces, &mut out_face_colors, v[0], m01, m20, c[0]);
        emit(&mut out_faces, &mut out_face_colors, m01, v[1], m12, c[1]);
        emit(&mut out_faces, &mut out_face_colors, m12, v[2], m20, c[2]);
        let p0 = vertices[v[0]];
        let p1 = vertices[v[1]];
        let p2 = vertices[v[2]];
        let sq = |a: [f32; 3], b: [f32; 3]| -> f32 {
            let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
            d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
        };
        let sq_opposite_v0 = sq(p2, p1);
        let sq_opposite_v1 = sq(p0, p2);
        let sq_opposite_v2 = sq(p1, p0);
        let mut widest = 0usize;
        let mut widest_len = sq_opposite_v0;
        if sq_opposite_v1 > widest_len {
            widest = 1;
            widest_len = sq_opposite_v1;
        }
        if sq_opposite_v2 > widest_len {
            widest = 2;
        }
        match widest {
            0 => {
                let mc = append_interior_midpoint(&mut out_vertices, m20, m01);
                emit(&mut out_faces, &mut out_face_colors, m12, m20, mc, c[1]);
                emit(&mut out_faces, &mut out_face_colors, mc, m01, m12, c[2]);
            }
            1 => {
                let mc = append_interior_midpoint(&mut out_vertices, m01, m12);
                emit(&mut out_faces, &mut out_face_colors, m20, m01, mc, c[0]);
                emit(&mut out_faces, &mut out_face_colors, mc, m12, m20, c[2]);
            }
            _ => {
                let mc = append_interior_midpoint(&mut out_vertices, m12, m20);
                emit(&mut out_faces, &mut out_face_colors, m01, m12, mc, c[1]);
                emit(&mut out_faces, &mut out_face_colors, mc, m20, m01, c[0]);
            }
        }
    }
    Some((out_vertices, out_faces, out_face_colors))
}

pub fn face_colors_to_painting(
    mesh: &TexturedMesh,
    settings: &TexturePaintingSettings,
) -> Result<PaintedMesh, SliceError> {
    if mesh.vertices.is_empty()
        || mesh.indices.is_empty()
        || mesh.precomputed_face_colors.is_empty()
    {
        return Err(SliceError::InvalidInput(
            "Texture import has no face colors.".into(),
        ));
    }
    let face_count = mesh.indices.len();
    let mut face_colors = vec![[128u8; 3]; face_count];
    for (index, color) in face_colors.iter_mut().enumerate() {
        if let Some(source) = mesh.precomputed_face_colors.get(index) {
            *color = *source;
        }
    }
    if !mesh.precomputed_vertex_colors.is_empty()
        && mesh.precomputed_vertex_colors.len() == mesh.vertices.len()
        && face_count < settings.oversampling_min_face_count
    {
        let Some((centers, ids)) =
            quantize_vertex_colors(&mesh.precomputed_vertex_colors, settings)
        else {
            return Err(SliceError::InvalidInput(
                "Vertex color quantization failed.".into(),
            ));
        };
        let Some((vertices, indices, colors)) =
            adaptive_split_by_vertex_clusters(&mesh.vertices, &mesh.indices, &ids, &centers)
        else {
            return Err(SliceError::InvalidInput(
                "Adaptive vertex-color split failed.".into(),
            ));
        };
        return Ok(PaintedMesh {
            vertices,
            indices,
            face_colors: colors,
            cluster_colors: centers,
        });
    }
    Err(SliceError::InvalidInput(
        "The generic texture import route is not available yet.".into(),
    ))
}
