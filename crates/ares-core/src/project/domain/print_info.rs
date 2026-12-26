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
    let mut volume_sum = 0.0f32;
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
        // `ModelObject::raw_mesh` (`Model.cpp:1690-1701`) lets
        // `TriangleMesh::transform` (`TriangleMesh.cpp:353-363`) multiply the
        // cached raw-mesh volume by the transform determinant instead of
        // recomputing it from transformed vertices.
        let raw_vertices: Vec<[f32; 3]> = volume
            .mesh()
            .vertices()
            .iter()
            .map(|vertex| [vertex.x as f32, vertex.y as f32, vertex.z as f32])
            .collect();
        let raw_volume = f64::from(crate::its_volume::its_volume(
            &raw_vertices,
            volume.mesh().triangles().iter().copied(),
        ));
        let scaled = (raw_volume * transform.linear_determinant()) as f32;
        volume_sum += scaled;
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
    let mut stats = mesh_stats(&vertices, &triangles);
    stats.volume = volume_sum;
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
    min: [f64; 3],
    max: [f64; 3],
    size: [f64; 3],
    facets: usize,
    volume: f32,
    open_edges: usize,
    parts: usize,
}

fn mesh_stats(vertices: &[[f32; 3]], triangles: &[[u32; 3]]) -> MeshStats {
    // `Model.cpp:2572-2573` reads `BoundingBoxf3` (`Vec3d`) and computes
    // `bb.size()` (`max - min`) in `f64` from the `f32` mesh bounds.
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for vertex in vertices {
        for axis in 0..3 {
            let value = f64::from(vertex[axis]);
            min[axis] = min[axis].min(value);
            max[axis] = max[axis].max(value);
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
        volume: crate::its_volume::its_volume(vertices, triangles.iter().copied()),
        open_edges: neighbors
            .iter()
            .flat_map(|slots| slots.iter())
            .filter(|slot| **slot < 0)
            .count(),
        parts: count_patches(&neighbors),
    }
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
