//! `GLGizmoMeshBoolean::generate_new_volume` (`GLGizmoMeshBoolean.cpp:470-536`).

use super::assemble::merge::volume_sort_key;
use super::painting::{SavedPainting, restore_painting};
use super::{Point3d, Project, ProjectMesh, ProjectVolume, Transform3d};
use crate::SliceError;
use crate::geometry::mesh_boolean::{BooleanOp, boolean_pair};
use crate::plater::SINKING_Z_THRESHOLD;

/// The source replacement of one boolean, before the list deletes the tool.
pub(crate) struct MeshBooleanBegin {
    pub(crate) volume_id: u32,
    pub(crate) volume_index: usize,
    pub(crate) tool_index: usize,
    pub(crate) was_sinking: bool,
    pub(crate) delete_tool: bool,
}

impl Project {
    /// Runs one boolean on `(object, source, tool)`. Returns `None` when the
    /// result is empty or the engine refuses, leaving the model untouched.
    pub(crate) fn mesh_boolean(
        &mut self,
        (object, source, tool): (usize, usize, usize),
        operation: BooleanOp,
        (delete_input, keep_painting): (bool, bool),
    ) -> Result<Option<MeshBooleanBegin>, SliceError> {
        let item = &self.objects[object];
        let source_mesh = object_mesh(&item.volumes[source]);
        let tool_mesh = object_mesh(&item.volumes[tool]);
        let result = match boolean_pair(&source_mesh, &tool_mesh, operation) {
            Ok(result) if !result.mesh.indices.is_empty() => result.mesh,
            Ok(_) | Err(_) => return Ok(None),
        };
        let saved = if keep_painting {
            save_paintings(&item.volumes[source], &item.volumes[tool], operation)
        } else {
            Vec::new()
        };
        let was_sinking = super::model_file::object_min_z(item) < SINKING_Z_THRESHOLD;
        let source_name = item.volumes[source].name().to_owned();
        let source_type = item.volumes[source].volume_type();
        let source_overrides = item.volumes[source].region_overrides().clone();
        let source_other = item.volumes[source].other_options.clone();
        let source_config = item.volumes[source].config_edits.clone();

        let (shift, vertices, indices) = center_result(result.vertices, result.indices);
        let mut mesh = ProjectMesh::new(
            vertices
                .into_iter()
                .map(|[x, y, z]| Point3d::new(f64::from(x), f64::from(y), f64::from(z)))
                .collect(),
            indices,
            Vec::new(),
        );
        for painting in &saved {
            restore_painting(&mut mesh, Some(painting), shift, None, true)?;
        }
        let suffix = match operation {
            BooleanOp::Union => "union",
            BooleanOp::Difference => "difference",
            BooleanOp::Intersection => "intersection",
        };
        let id = self.allocate_volume_ids(1);
        let transform = Transform3d::IDENTITY.pretranslated(shift);
        let mut new_volume = ProjectVolume::new(
            String::new(),
            id,
            mesh,
            transform,
            (
                format!("{source_name} - {suffix}"),
                source_type,
                source_overrides,
                Transform3d::IDENTITY,
            ),
        );
        new_volume.other_options = source_other;
        new_volume.config_edits = source_config;
        new_volume.set_local_mesh_center_shift([shift.x, shift.y, shift.z]);

        let item = &mut self.objects[object];
        item.volumes.push(new_volume);
        let last = item.volumes.len() - 1;
        item.volumes.swap(source, last);
        self.delete_volume(object, last)?;
        let volume_id = self.objects[object].volumes[source].id();
        Ok(Some(MeshBooleanBegin {
            volume_id,
            volume_index: source,
            tool_index: tool,
            was_sinking,
            delete_tool: operation == BooleanOp::Union || delete_input,
        }))
    }

    /// Sorts the parts, applies the bed rule and syncs the imported copies after
    /// the list deleted (or refused to delete) the tool.
    pub(crate) fn finish_mesh_boolean(
        &mut self,
        object: usize,
        new_volume_id: u32,
        was_sinking: bool,
    ) -> usize {
        let item = &mut self.objects[object];
        item.volumes.sort_by_key(volume_sort_key);
        let new_index = item
            .volumes
            .iter()
            .position(|volume| volume.id() == new_volume_id)
            .expect("the new volume stays in the object");
        if !was_sinking || super::model_file::object_min_z(item) >= SINKING_Z_THRESHOLD {
            item.ensure_on_bed();
        }
        item.import_instances = item.instances.clone();
        new_index
    }
}

fn save_paintings(
    source: &ProjectVolume,
    tool: &ProjectVolume,
    operation: BooleanOp,
) -> Vec<SavedPainting> {
    let mut saved = Vec::new();
    if let Some(mut painting) = source.save_painting() {
        painting.transform_mesh(source.transform());
        saved.push(painting);
    }
    if operation != BooleanOp::Difference
        && let Some(mut painting) = tool.save_painting()
    {
        painting.transform_mesh(tool.transform());
        saved.push(painting);
    }
    saved
}

fn object_mesh(volume: &ProjectVolume) -> crate::IndexedTriangleSet {
    let transform = volume.transform();
    let flip = transform.linear_determinant() < 0.0;
    let vertices = volume
        .mesh()
        .vertices()
        .iter()
        .map(|vertex| {
            let point = transform.transform_point(Point3d::new(
                f64::from(vertex.x as f32),
                f64::from(vertex.y as f32),
                f64::from(vertex.z as f32),
            ));
            [point.x as f32, point.y as f32, point.z as f32]
        })
        .collect();
    let indices = volume
        .mesh()
        .triangles()
        .iter()
        .map(|&[a, b, c]| if flip { [a, c, b] } else { [a, b, c] })
        .collect();
    crate::IndexedTriangleSet { vertices, indices }
}

fn center_result(
    vertices: Vec<[f32; 3]>,
    indices: Vec<[u32; 3]>,
) -> (Point3d, Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let mut min = [f64::MAX; 3];
    let mut max = [f64::MIN; 3];
    for vertex in &vertices {
        for axis in 0..3 {
            let value = f64::from(vertex[axis]);
            min[axis] = min[axis].min(value);
            max[axis] = max[axis].max(value);
        }
    }
    let shift = Point3d::new(
        (min[0] + max[0]) * 0.5,
        (min[1] + max[1]) * 0.5,
        (min[2] + max[2]) * 0.5,
    );
    let centered = vertices
        .iter()
        .map(|vertex| {
            [
                vertex[0] - shift.x as f32,
                vertex[1] - shift.y as f32,
                vertex[2] - shift.z as f32,
            ]
        })
        .collect();
    (shift, centered, indices)
}
