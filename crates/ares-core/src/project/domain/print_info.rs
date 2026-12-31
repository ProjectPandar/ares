//! `ModelObject::print_info` (`Model.cpp:2564-2603`) and `Model::add_default_instances`
//! (`Model.cpp:805-812`) for the CLI `--info` action. The stats follow
//! `TriangleMesh::fill_initial_stats` (`TriangleMesh.cpp:62-70`): `its_volume`
//! (`TriangleMesh.cpp:1479-1498`), opposite-direction face neighbors
//! (`MeshSplitImpl.hpp:233-272`), patch components (`MeshSplitImpl.hpp:217-230`), and
//! open edges (`TriangleMesh.cpp:1575-1583`).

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
    let mut transformed_volume = 0.0_f32;
    for volume in volumes {
        let transform = volume.transform();
        let transform = if transform
            .as_matrix()
            .iter()
            .flatten()
            .any(|value| !value.is_finite())
        {
            transform.then(Transform3d::IDENTITY)
        } else {
            transform
        };
        let base = vertices.len() as u32;
        let raw_volume = volume.mesh().stats_volume();
        transformed_volume += (f64::from(raw_volume) * transform.linear_determinant()) as f32;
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
    let mut stats = mesh_stats(&vertices, &triangles);
    stats.volume = transformed_volume;
    let header = std::path::Path::new(source_path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut text = format!(
        "[{header}]\n\
             size_x = {}\n\
             size_y = {}\n\
             size_z = {}\n\
             min_x = {}\n\
             min_y = {}\n\
             min_z = {}\n\
             max_x = {}\n\
             max_y = {}\n\
             max_z = {}\n\
             number_of_facets = {}\n\
             manifold = {}\n",
        fixed_number(stats.size[0]),
        fixed_number(stats.size[1]),
        fixed_number(stats.size[2]),
        fixed_number(stats.min[0]),
        fixed_number(stats.min[1]),
        fixed_number(stats.min[2]),
        fixed_number(stats.max[0]),
        fixed_number(stats.max[1]),
        fixed_number(stats.max[2]),
        stats.facets,
        if stats.open_edges == 0 { "yes" } else { "no" },
    );
    if stats.open_edges > 0 {
        text.push_str(&format!("open_edges = {}\n", stats.open_edges));
    }
    push_repaired_lines(&mut text, &repaired);
    text.push_str(&format!(
        "number_of_parts =  {}\nvolume = {}\n",
        stats.parts,
        fixed_number(f64::from(stats.volume))
    ));
    Ok(text)
}

fn fixed_number(value: f64) -> String {
    if let Some(text) = crate::options::nonfinite_number(value) {
        return text.to_owned();
    }
    format!("{value:.6}")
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
    // `TriangleMesh.hpp:392-405`: Eigen `cwiseMin` / `cwiseMax` start from the
    // first vertex and keep an existing NaN; `BoundingBox3Base::size` then
    // subtracts the f64 bounds.
    let mut min = vertices
        .first()
        .map(|vertex| vertex.map(f64::from))
        .unwrap_or([0.0; 3]);
    let mut max = min;
    for vertex in vertices {
        for axis in 0..3 {
            let value = f64::from(vertex[axis]);
            if value < min[axis] {
                min[axis] = value;
            }
            if value > max[axis] {
                max[axis] = value;
            }
        }
    }
    let size = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
    let neighbors = crate::mesh_slicer::opposite_face_neighbors(triangles, vertices.len());
    MeshStats {
        min,
        max,
        size,
        facets: triangles.len(),
        volume: 0.0,
        open_edges: open_edges_from_neighbors(&neighbors),
        parts: count_patches(&neighbors),
    }
}

fn open_edges_from_neighbors(neighbors: &[[i32; 3]]) -> usize {
    neighbors
        .iter()
        .flat_map(|slots| slots.iter())
        .filter(|slot| **slot < 0)
        .count()
}

/// `TriangleMesh.cpp:1575-1583` open edges for `mesh_health`.
pub(crate) fn open_edges(triangles: &[[u32; 3]], vertex_count: usize) -> usize {
    open_edges_from_neighbors(&crate::mesh_slicer::opposite_face_neighbors(
        triangles,
        vertex_count,
    ))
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
