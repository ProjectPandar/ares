//! The vertex-colour route of `TextureToColor.cpp:387-585,969-1055`:
//! quantize the per-vertex colours and split only across cluster boundaries.

use std::collections::HashMap;

use super::{
    PaintedMesh, TextureComputeOutcome, TexturePaintingSettings, TexturedMesh,
    color::{calc_nearest_color_id, cluster_adaptive_with, cluster_k_means},
};
use crate::SliceError;

fn check_cancelled(cancelled: &dyn Fn() -> bool) -> Result<(), SliceError> {
    if cancelled() {
        Err(SliceError::Canceled)
    } else {
        Ok(())
    }
}

fn open_mesh(faces: &[[u32; 3]]) -> bool {
    crate::mesh_slicer::open_edges_from_neighbors(&crate::mesh_slicer::opposite_face_neighbors(
        faces,
    )) != 0
}

type VertexClusterSplit = (Vec<[f32; 3]>, Vec<[u32; 3]>, Vec<[u8; 3]>);

fn quantize_vertex_colors(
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

fn adaptive_split_by_vertex_clusters(
    vertices: &[[f32; 3]],
    faces: &[[u32; 3]],
    vertex_cluster_ids: &[usize],
    cluster_centers: &[[u8; 3]],
) -> Option<VertexClusterSplit> {
    if vertices.is_empty() || faces.is_empty() || cluster_centers.is_empty() {
        return None;
    }
    if vertex_cluster_ids.len() != vertices.len() {
        return None;
    }
    let mut out = SplitBuilder {
        vertices: vertices.to_vec(),
        faces: Vec::with_capacity(faces.len() * 5),
        face_colors: Vec::with_capacity(faces.len() * 5),
        edge_to_mid: HashMap::with_capacity(faces.len() * 3 / 2),
        centers: cluster_centers,
    };
    for face in faces {
        let v = [face[0] as usize, face[1] as usize, face[2] as usize];
        let c = [
            vertex_cluster_ids[v[0]],
            vertex_cluster_ids[v[1]],
            vertex_cluster_ids[v[2]],
        ];
        if c[0] == c[1] && c[1] == c[2] {
            out.emit(v, c[0]);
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
            let m_ij = out.edge_midpoint(v[i], v[j]);
            let m_ki = out.edge_midpoint(v[k], v[i]);
            out.emit([v[i], m_ij, m_ki], c[i]);
            out.emit([m_ij, v[j], m_ki], c[j]);
            out.emit([v[j], v[k], m_ki], c[j]);
            continue;
        }
        let m01 = out.edge_midpoint(v[0], v[1]);
        let m12 = out.edge_midpoint(v[1], v[2]);
        let m20 = out.edge_midpoint(v[2], v[0]);
        out.emit([v[0], m01, m20], c[0]);
        out.emit([m01, v[1], m12], c[1]);
        out.emit([m12, v[2], m20], c[2]);
        let p = [vertices[v[0]], vertices[v[1]], vertices[v[2]]];
        let sq = |a: [f32; 3], b: [f32; 3]| -> f32 {
            let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
            d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
        };
        let opposite = [sq(p[2], p[1]), sq(p[0], p[2]), sq(p[1], p[0])];
        let widest = opposite
            .iter()
            .enumerate()
            .fold((0usize, opposite[0]), |best, (index, &value)| {
                if value > best.1 { (index, value) } else { best }
            })
            .0;
        match widest {
            0 => {
                let mc = out.inner_midpoint(m20, m01);
                out.emit([m12, m20, mc], c[1]);
                out.emit([mc, m01, m12], c[2]);
            }
            1 => {
                let mc = out.inner_midpoint(m01, m12);
                out.emit([m20, m01, mc], c[0]);
                out.emit([mc, m12, m20], c[2]);
            }
            _ => {
                let mc = out.inner_midpoint(m12, m20);
                out.emit([m01, m12, mc], c[1]);
                out.emit([mc, m20, m01], c[0]);
            }
        }
    }
    Some((out.vertices, out.faces, out.face_colors))
}

struct SplitBuilder<'a> {
    vertices: Vec<[f32; 3]>,
    faces: Vec<[u32; 3]>,
    face_colors: Vec<[u8; 3]>,
    edge_to_mid: HashMap<u64, usize>,
    centers: &'a [[u8; 3]],
}

impl SplitBuilder<'_> {
    fn edge_key(a: usize, b: usize) -> u64 {
        if a < b {
            ((a as u64) << 32) | b as u64
        } else {
            ((b as u64) << 32) | a as u64
        }
    }

    fn midpoint(&mut self, a: usize, b: usize) -> usize {
        let pa = self.vertices[a];
        let pb = self.vertices[b];
        let index = self.vertices.len();
        self.vertices.push([
            (pa[0] + pb[0]) * 0.5_f32,
            (pa[1] + pb[1]) * 0.5_f32,
            (pa[2] + pb[2]) * 0.5_f32,
        ]);
        index
    }

    fn edge_midpoint(&mut self, a: usize, b: usize) -> usize {
        let key = Self::edge_key(a, b);
        if let Some(&index) = self.edge_to_mid.get(&key) {
            return index;
        }
        let index = self.midpoint(a, b);
        self.edge_to_mid.insert(key, index);
        index
    }

    fn inner_midpoint(&mut self, a: usize, b: usize) -> usize {
        self.midpoint(a, b)
    }

    fn emit(&mut self, face: [usize; 3], cluster: usize) {
        self.faces
            .push([face[0] as u32, face[1] as u32, face[2] as u32]);
        self.face_colors.push(self.centers[cluster]);
    }
}

pub fn face_colors_to_painting(
    mesh: &TexturedMesh,
    settings: &TexturePaintingSettings,
) -> Result<PaintedMesh, SliceError> {
    match face_colors_to_painting_with_cancel(mesh, settings, &|| false)? {
        TextureComputeOutcome::Painted(painted) => Ok(painted),
        TextureComputeOutcome::NeedsRepair => {
            Err(SliceError::InvalidInput("Mesh repair is required.".into()))
        }
    }
}

pub(super) fn face_colors_to_painting_with_cancel(
    mesh: &TexturedMesh,
    settings: &TexturePaintingSettings,
    cancelled: &dyn Fn() -> bool,
) -> Result<TextureComputeOutcome, SliceError> {
    check_cancelled(cancelled)?;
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
        return Ok(TextureComputeOutcome::Painted(PaintedMesh {
            vertices,
            indices,
            face_colors: colors,
            cluster_colors: centers,
        }));
    }
    if open_mesh(&mesh.indices) {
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
    check_cancelled(cancelled)?;
    let mut vertices = mesh.vertices.clone();
    let faces = mesh.indices.clone();
    let colors =
        super::generic::repair_cluster_smooth(&mut vertices, &faces, &mut face_colors, settings)
            .ok_or_else(|| SliceError::InvalidInput("Texture color clustering failed.".into()))?;
    check_cancelled(cancelled)?;
    Ok(TextureComputeOutcome::Painted(
        super::generic::extract_painted_mesh(vertices, faces, colors),
    ))
}
