//! `ModelObject::print_info` (`Model.cpp:2564-2603`) and `Model::add_default_instances`
//! (`Model.cpp:805-812`) for the CLI `--info` action. The stats follow
//! `TriangleMesh::fill_initial_stats` (`TriangleMesh.cpp:62-70`): `its_volume`
//! (`TriangleMesh.cpp:1479-1498`), opposite-direction face neighbors
//! (`MeshSplitImpl.hpp:233-272`), patch components (`MeshSplitImpl.hpp:217-230`), and
//! open edges (`TriangleMesh.cpp:1575-1583`).

use std::collections::HashMap;

use crate::{SliceError, project::model_settings::MeshStatistics};

use super::{
    Project, ProjectInstance, ProjectObject, ProjectVolume, ProjectVolumeType, Transform3d,
};

impl Project {
    /// `Model::add_default_instances`: objects without instances gain one.
    pub fn add_default_instances(&mut self) {
        for object in &mut self.objects {
            if object.instances.is_empty() {
                object.instances.push(ProjectInstance::new(
                    [object.id, 0, object.id],
                    true,
                    true,
                    Transform3d::IDENTITY,
                ));
            }
        }
    }

    /// `Model::print_info`: one block per object, in object order.
    pub fn print_info_text(&self) -> Result<String, SliceError> {
        let mut text = String::new();
        for object in &self.objects {
            text.push_str(&object.print_info_text()?);
        }
        Ok(text)
    }
}

impl ProjectObject {
    pub fn print_info_text(&self) -> Result<String, SliceError> {
        self.print_info_for_source(&self.source_model_path)
    }

    /// Use the positional model path for saved archives (Model.cpp:2564–2603).
    pub fn print_info_for_source(&self, source: &str) -> Result<String, SliceError> {
        let volumes: Vec<&ProjectVolume> = self
            .volumes
            .iter()
            .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
            .collect();
        raw_mesh_print_info_text(source, &volumes)
    }
}

pub(super) fn raw_mesh_print_info_text(
    source_path: &str,
    volumes: &[&ProjectVolume],
) -> Result<String, SliceError> {
    let mut vertices: Vec<[f32; 3]> = Vec::new();
    let mut triangles: Vec<[u32; 3]> = Vec::new();
    let mut repaired = MeshStatistics::default();
    for volume in volumes {
        let transform = volume.transform();
        let base = vertices.len() as u32;
        vertices.extend(volume.mesh().vertices().iter().map(|vertex| {
            let point = transform.transform_point(*vertex);
            [point.x as f32, point.y as f32, point.z as f32]
        }));
        triangles.extend(
            volume
                .mesh()
                .triangles()
                .iter()
                .map(|triangle| [triangle[0] + base, triangle[1] + base, triangle[2] + base]),
        );
        let stats = volume.mesh().repair_statistics();
        repaired.edges_fixed += stats.edges_fixed;
        repaired.degenerate_facets += stats.degenerate_facets;
        repaired.facets_removed += stats.facets_removed;
        repaired.facets_reversed += stats.facets_reversed;
        repaired.backwards_edges += stats.backwards_edges;
    }
    if triangles.iter().any(|triangle| {
        let points = [
            vertices[triangle[0] as usize],
            vertices[triangle[1] as usize],
            vertices[triangle[2] as usize],
        ];
        points[0] == points[1] || points[1] == points[2] || points[2] == points[0]
    }) {
        return Err(SliceError::InvalidInput(
            "degenerate facet: import repair statistics are unavailable for this domain".to_owned(),
        ));
    }
    let stats = mesh_stats(&vertices, &triangles);
    let header = std::path::Path::new(source_path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut text = format!(
        "[{header}]\n\
             size_x = {:.6}\n\
             size_y = {:.6}\n\
             size_z = {:.6}\n\
             min_x = {:.6}\n\
             min_y = {:.6}\n\
             min_z = {:.6}\n\
             max_x = {:.6}\n\
             max_y = {:.6}\n\
             max_z = {:.6}\n\
             number_of_facets = {}\n\
             manifold = {}\n",
        stats.size[0],
        stats.size[1],
        stats.size[2],
        stats.min[0],
        stats.min[1],
        stats.min[2],
        stats.max[0],
        stats.max[1],
        stats.max[2],
        stats.facets,
        if stats.open_edges == 0 { "yes" } else { "no" },
    );
    if stats.open_edges > 0 {
        text.push_str(&format!("open_edges = {}\n", stats.open_edges));
    }
    push_repaired_lines(&mut text, &repaired);
    text.push_str(&format!(
        "number_of_parts =  {}\nvolume = {:.6}\n",
        stats.parts, stats.volume
    ));
    Ok(text)
}

fn push_repaired_lines(text: &mut String, repaired: &MeshStatistics) {
    if repaired.degenerate_facets == 0
        && repaired.edges_fixed == 0
        && repaired.facets_removed == 0
        && repaired.facets_reversed == 0
        && repaired.backwards_edges == 0
    {
        return;
    }
    if repaired.degenerate_facets > 0 {
        text.push_str(&format!(
            "degenerate_facets = {}\n",
            repaired.degenerate_facets
        ));
    }
    if repaired.edges_fixed > 0 {
        text.push_str(&format!("edges_fixed = {}\n", repaired.edges_fixed));
    }
    if repaired.facets_removed > 0 {
        text.push_str(&format!("facets_removed = {}\n", repaired.facets_removed));
    }
    if repaired.facets_reversed > 0 {
        text.push_str(&format!("facets_reversed = {}\n", repaired.facets_reversed));
    }
    if repaired.backwards_edges > 0 {
        text.push_str(&format!("backwards_edges = {}\n", repaired.backwards_edges));
    }
}

struct MeshStats {
    min: [f32; 3],
    max: [f32; 3],
    size: [f32; 3],
    facets: usize,
    volume: f32,
    open_edges: usize,
    parts: usize,
}

fn mesh_stats(vertices: &[[f32; 3]], triangles: &[[u32; 3]]) -> MeshStats {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for vertex in vertices {
        for axis in 0..3 {
            min[axis] = min[axis].min(vertex[axis]);
            max[axis] = max[axis].max(vertex[axis]);
        }
    }
    if vertices.is_empty() {
        min = [0.0; 3];
        max = [0.0; 3];
    }
    let size = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
    let neighbors = face_neighbors(triangles);
    MeshStats {
        min,
        max,
        size,
        facets: triangles.len(),
        volume: its_volume(vertices, triangles),
        open_edges: neighbors
            .iter()
            .flat_map(|slots| slots.iter())
            .filter(|slot| **slot < 0)
            .count(),
        parts: count_patches(&neighbors),
    }
}

/// `its_volume`: signed area-times-height accumulation in float, fanned from the
/// triangle's first vertex against the mesh's first vertex.
pub(super) fn its_volume(vertices: &[[f32; 3]], triangles: &[[u32; 3]]) -> f32 {
    let Some(p0) = vertices.first().copied() else {
        return 0.0;
    };
    let mut volume = 0.0f32;
    for triangle in triangles {
        let a = vertices[triangle[0] as usize];
        let b = vertices[triangle[1] as usize];
        let c = vertices[triangle[2] as usize];
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let cross = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let norm = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
        let area = 0.5 * norm;
        let height = if norm > 0.0 {
            (cross[0] / norm) * (a[0] - p0[0])
                + (cross[1] / norm) * (a[1] - p0[1])
                + (cross[2] / norm) * (a[2] - p0[2])
        } else {
            0.0
        };
        volume += (area * height) / 3.0;
    }
    volume
}

/// Opposite-direction face neighbors per edge slot (`its_triangle_edge` order:
/// (v0,v1), (v1,v2), (v2,v0)); -1 where no opposite face pairs the edge.
fn face_neighbors(triangles: &[[u32; 3]]) -> Vec<[i32; 3]> {
    let mut by_vertex: HashMap<u32, Vec<usize>> = HashMap::new();
    for (face, triangle) in triangles.iter().enumerate() {
        for vertex in triangle {
            by_vertex.entry(*vertex).or_default().push(face);
        }
    }
    let mut neighbors = vec![[-1i32; 3]; triangles.len()];
    for face in 0..triangles.len() {
        for slot in 0..3 {
            pair_edge_slot(triangles, &by_vertex, &mut neighbors, face, slot);
        }
    }
    neighbors
}

fn pair_edge_slot(
    triangles: &[[u32; 3]],
    by_vertex: &HashMap<u32, Vec<usize>>,
    neighbors: &mut [[i32; 3]],
    face: usize,
    slot: usize,
) {
    if neighbors[face][slot] >= 0 {
        return;
    }
    let (first, second) = edge(triangles[face], slot);
    let Some(candidates) = by_vertex.get(&first) else {
        return;
    };
    let pair = candidates
        .iter()
        .copied()
        .filter(|&other| other > face)
        .find_map(|other| {
            opposite_slot(triangles[other], first, second)
                .filter(|&vi| neighbors[other][vi] < 0)
                .map(|vi| (other, vi))
        });
    if let Some((other, vertex_index)) = pair {
        neighbors[face][slot] = other as i32;
        neighbors[other][vertex_index] = face as i32;
    }
}

fn opposite_slot(triangle: [u32; 3], first: u32, second: u32) -> Option<usize> {
    let vertex_index = triangle.iter().position(|v| *v == second)?;
    (triangle[(vertex_index + 1) % 3] == first).then_some(vertex_index)
}

fn edge(triangle: [u32; 3], slot: usize) -> (u32, u32) {
    (triangle[slot], triangle[(slot + 1) % 3])
}

/// Patch components over the neighbor relation (`its_number_of_patches`).
fn count_patches(neighbors: &[[i32; 3]]) -> usize {
    let mut visited = vec![false; neighbors.len()];
    let mut parts = 0;
    for start in 0..neighbors.len() {
        if !visited[start] {
            parts += 1;
            visit_patch(neighbors, &mut visited, start);
        }
    }
    parts
}

fn visit_patch(neighbors: &[[i32; 3]], visited: &mut [bool], start: usize) {
    let mut stack = vec![start];
    visited[start] = true;
    while let Some(face) = stack.pop() {
        for next in neighbors[face] {
            if next >= 0 && !visited[next as usize] {
                visited[next as usize] = true;
                stack.push(next as usize);
            }
        }
    }
}
