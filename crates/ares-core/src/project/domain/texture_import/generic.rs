//! The generic repair/cluster/smooth route shared by MTL face colours and
//! texture sampling (`TextureToColor.cpp:587-797,969-1055`).

use std::collections::{BTreeSet, VecDeque};

use super::{
    PaintedMesh, TexturePaintingSettings,
    color::{
        calc_nearest_color_id, calc_rgb_color_difference_by_ciede2000, cluster_adaptive_with,
        cluster_k_means,
    },
    smooth::smooth_region,
};

pub(super) fn repair_cluster_smooth(
    vertices: &mut Vec<[f32; 3]>,
    faces: &[[u32; 3]],
    face_colors: &mut Vec<[u8; 3]>,
    settings: &TexturePaintingSettings,
) -> Option<Vec<[u8; 3]>> {
    if vertices.is_empty() || faces.is_empty() || face_colors.len() != faces.len() {
        return None;
    }
    let mut faces = faces.to_vec();
    if crate::mesh_slicer::open_edges_from_neighbors(&crate::mesh_slicer::opposite_face_neighbors(
        &faces,
    )) != 0
        && settings.mesh_repair_decision == super::MeshRepairDecision::RepairAndImport
    {
        super::repair::repair_mesh(vertices, &mut faces, face_colors);
    }
    if !is_mesh_halfedge_compatible(vertices.len(), &faces) {
        return None;
    }
    let adaptive = settings.target_colors_num == 0;
    let mut cluster_centers = if adaptive {
        cluster_adaptive_with(
            face_colors,
            true,
            settings.max_color_distance,
            settings.max_cluster_k,
        )
    } else {
        cluster_k_means(face_colors, settings.target_colors_num, true)
    };
    if cluster_centers.is_empty() {
        return None;
    }
    let mut labels: Vec<usize> = face_colors
        .iter()
        .map(|&color| calc_nearest_color_id(&cluster_centers, color))
        .collect();
    let mut clustered: Vec<[u8; 3]> = labels.iter().map(|&label| cluster_centers[label]).collect();
    if adaptive {
        discard_unused_cluster_centers(&mut cluster_centers, &mut labels)?;
    } else {
        ensure_all_cluster_centers_used(face_colors, &cluster_centers, &mut labels)?;
    }
    if !smooth_region(vertices, &faces, &mut labels, settings.smooth_weight) {
        return None;
    }
    if adaptive {
        discard_unused_cluster_centers(&mut cluster_centers, &mut labels)?;
    } else {
        ensure_all_cluster_centers_used(face_colors, &cluster_centers, &mut labels)?;
    }
    for (color, &label) in clustered.iter_mut().zip(&labels) {
        *color = cluster_centers[label];
    }
    face_colors.clone_from(&clustered);
    Some(clustered)
}

pub(super) fn extract_painted_mesh(
    vertices: Vec<[f32; 3]>,
    faces: Vec<[u32; 3]>,
    face_colors: Vec<[u8; 3]>,
) -> PaintedMesh {
    let unique: BTreeSet<[u8; 3]> = face_colors.iter().copied().collect();
    PaintedMesh {
        vertices,
        indices: faces,
        face_colors,
        cluster_colors: unique.into_iter().collect(),
    }
}

fn count_labels(labels: &[usize], count: usize) -> Vec<usize> {
    let mut usage = vec![0usize; count];
    for &label in labels {
        if label < count {
            usage[label] += 1;
        }
    }
    usage
}

fn discard_unused_cluster_centers(centers: &mut Vec<[u8; 3]>, labels: &mut [usize]) -> Option<()> {
    if centers.is_empty() {
        return None;
    }
    let usage = count_labels(labels, centers.len());
    let mut remap = vec![usize::MAX; centers.len()];
    let mut used = Vec::new();
    for (id, &center) in centers.iter().enumerate() {
        if usage[id] == 0 {
            continue;
        }
        remap[id] = used.len();
        used.push(center);
    }
    if used.is_empty() {
        return None;
    }
    if used.len() != centers.len() {
        for label in labels.iter_mut() {
            let mapped = *remap.get(*label).unwrap_or(&usize::MAX);
            if mapped == usize::MAX {
                return None;
            }
            *label = mapped;
        }
        *centers = used;
    }
    Some(())
}

fn ensure_all_cluster_centers_used(
    source: &[[u8; 3]],
    centers: &[[u8; 3]],
    labels: &mut [usize],
) -> Option<()> {
    if source.len() != labels.len() || centers.is_empty() || centers.len() > labels.len() {
        return None;
    }
    let mut usage = count_labels(labels, centers.len());
    for cluster_id in 0..centers.len() {
        if usage[cluster_id] != 0 {
            continue;
        }
        let mut best_cost = f64::MAX;
        let mut best_face = usize::MAX;
        let mut best_old = usize::MAX;
        for (fid, &old_cluster_id) in labels.iter().enumerate() {
            if old_cluster_id >= centers.len() || usage[old_cluster_id] <= 1 {
                continue;
            }
            let old_dist =
                calc_rgb_color_difference_by_ciede2000(source[fid], centers[old_cluster_id]);
            let new_dist = calc_rgb_color_difference_by_ciede2000(source[fid], centers[cluster_id]);
            let cost = new_dist - old_dist;
            if cost < best_cost {
                best_cost = cost;
                best_face = fid;
                best_old = old_cluster_id;
            }
        }
        if best_face == usize::MAX {
            continue;
        }
        labels[best_face] = cluster_id;
        usage[best_old] -= 1;
        usage[cluster_id] += 1;
    }
    usage.iter().all(|&count| count != 0).then_some(())
}

pub(super) fn is_mesh_halfedge_compatible(vertex_count: usize, faces: &[[u32; 3]]) -> bool {
    let mut adjacent_faces: Vec<Vec<usize>> = vec![Vec::new(); vertex_count];
    let mut edge_to_faces: Vec<Vec<usize>> = Vec::new();
    let mut prev_vertices: Vec<Vec<u32>> = vec![Vec::new(); vertex_count];
    let mut next_vertices: Vec<Vec<u32>> = vec![Vec::new(); vertex_count];
    let mut vertex_edges: Vec<Vec<(u32, usize)>> = vec![Vec::new(); vertex_count];
    for (fid, face) in faces.iter().enumerate() {
        if face[0] == face[1] || face[1] == face[2] || face[2] == face[0] {
            return false;
        }
        for (corner, &vertex) in face.iter().enumerate() {
            let vertex = vertex as usize;
            if vertex >= vertex_count {
                return false;
            }
            adjacent_faces[vertex].push(fid);
            let prev = face[(corner + 2) % 3];
            let next = face[(corner + 1) % 3];
            if prev_vertices[vertex].contains(&prev) || next_vertices[vertex].contains(&next) {
                return false;
            }
            prev_vertices[vertex].push(prev);
            next_vertices[vertex].push(next);
        }
        for edge in 0..3 {
            let a = face[edge];
            let b = face[(edge + 1) % 3];
            let edge_id = if let Some(&(_, id)) = vertex_edges[a as usize]
                .iter()
                .find(|&&(neighbor, _)| neighbor == b)
            {
                id
            } else {
                let id = edge_to_faces.len();
                vertex_edges[a as usize].push((b, id));
                vertex_edges[b as usize].push((a, id));
                edge_to_faces.push(Vec::new());
                id
            };
            edge_to_faces[edge_id].push(fid);
        }
    }
    for (vertex, adjacent) in adjacent_faces.iter().enumerate() {
        if adjacent.is_empty() {
            continue;
        }
        if !vertex_faces_connected(
            vertex,
            adjacent,
            faces,
            &vertex_edges[vertex],
            &edge_to_faces,
        ) {
            return false;
        }
    }
    true
}

fn vertex_faces_connected(
    vertex: usize,
    adjacent: &[usize],
    faces: &[[u32; 3]],
    vertex_edges: &[(u32, usize)],
    edge_to_faces: &[Vec<usize>],
) -> bool {
    let start = adjacent[0];
    let mut visited = vec![start];
    let mut queue = VecDeque::from([start]);
    while let Some(fid) = queue.pop_front() {
        let face = faces[fid];
        let Some(corner) = face.iter().position(|&v| v as usize == vertex) else {
            continue;
        };
        for neighbor in [face[(corner + 1) % 3], face[(corner + 2) % 3]] {
            let edge_id = vertex_edges
                .iter()
                .find(|&&(candidate, _)| candidate == neighbor)
                .map(|&(_, id)| id)
                .unwrap();
            enqueue_adjacent(&edge_to_faces[edge_id], adjacent, &mut visited, &mut queue);
        }
    }
    visited.len() == adjacent.len()
}

fn enqueue_adjacent(
    edge_faces: &[usize],
    adjacent: &[usize],
    visited: &mut Vec<usize>,
    queue: &mut VecDeque<usize>,
) {
    for &adjacent_fid in edge_faces {
        if adjacent.contains(&adjacent_fid) && !visited.contains(&adjacent_fid) {
            visited.push(adjacent_fid);
            queue.push_back(adjacent_fid);
        }
    }
}
