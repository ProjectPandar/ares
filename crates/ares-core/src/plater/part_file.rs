//! Load... from files for a part (`ObjectList::load_modifier`,
//! `GUI_ObjectList.cpp:2404-2532`): use the named model reader's geometry as
//! one mesh added to the selected object.

use crate::project::model_file::{leaf_name, read_model_file};
use crate::{PartType, Point3d, ProjectObject, ProjectVolumeType, SliceError, Transform3d};

use super::PlaterSession;

fn combined_mesh(objects: &[ProjectObject]) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    for object in objects {
        let instances: Vec<Transform3d> = if object.instances().is_empty() {
            vec![Transform3d::IDENTITY]
        } else {
            object
                .instances()
                .iter()
                .map(|instance| instance.transform())
                .collect()
        };
        let mut raw_vertices = Vec::new();
        let mut raw_triangles = Vec::new();
        for volume in object
            .volumes()
            .iter()
            .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
        {
            let base = raw_vertices.len() as u32;
            let matrix = volume.transform();
            for vertex in volume.mesh().vertices() {
                let point = matrix.transform_point(*vertex);
                raw_vertices.push([point.x as f32, point.y as f32, point.z as f32]);
            }
            raw_triangles.extend(
                volume
                    .mesh()
                    .triangles()
                    .iter()
                    .map(|triangle| [triangle[0] + base, triangle[1] + base, triangle[2] + base]),
            );
        }
        for instance in instances {
            let base = vertices.len() as u32;
            for vertex in &raw_vertices {
                let point = instance.transform_point(Point3d::new(
                    f64::from(vertex[0]),
                    f64::from(vertex[1]),
                    f64::from(vertex[2]),
                ));
                vertices.push([point.x as f32, point.y as f32, point.z as f32]);
            }
            triangles.extend(
                raw_triangles
                    .iter()
                    .map(|triangle| [triangle[0] + base, triangle[1] + base, triangle[2] + base]),
            );
        }
    }
    (vertices, triangles)
}

impl PlaterSession {
    /// `ObjectList::load_modifier` for one file: read its geometry without
    /// Plater::load_files' orientation/unit/merge steps, combine its model
    /// parts, center the new volume, set its source metadata and offset
    /// (`mesh_offset - first_volume.mesh_offset`), stable-sort and notify.
    pub fn load_part_file(
        &mut self,
        (object, instance): (usize, usize),
        filename: &str,
        bytes: &[u8],
        part_type: PartType,
    ) -> Result<usize, SliceError> {
        self.check(object, instance)?;
        let loaded = read_model_file(filename, bytes)?;
        let single =
            loaded.project.objects().len() == 1 && loaded.project.objects()[0].volumes().len() == 1;
        let loaded_shift = if single {
            loaded.project.objects()[0].volumes()[0].local_mesh_center_shift()
        } else {
            [0.0; 3]
        };
        let (vertices, triangles) = combined_mesh(loaded.project.objects());
        let volume_id = self.project.allocate_volume_ids(1);
        let leaf = leaf_name(filename);
        let (volume_type, precise_seam, _) = part_type.project_target();
        let mut volume = crate::ProjectVolume::indexed_volume_named(
            vertices,
            triangles,
            filename,
            (leaf, volume_type),
            volume_id,
        );
        volume.set_precise_seam(precise_seam);
        let source_shift = if single {
            loaded_shift
        } else {
            volume.local_mesh_center_shift()
        };
        let index = self.project.add_loaded_part_volume(
            object,
            volume,
            (filename, volume_type, source_shift),
        );
        self.finish_object_edit(object)?;
        Ok(index)
    }
}
