//! `ModelObject::add_volume` / `Model::add_object` for a new primitive object
//! (`Model.cpp:1389-1465,1576-1590,2806-2822`, `GUI_ObjectList.cpp:2789-2843`).

use super::{
    Point3d, Project, ProjectInstance, ProjectObject, ProjectVolume, ProjectVolumeType, Transform3d,
};
use crate::OrcaInt;
use crate::options::RegionOptionOverrides;

impl ProjectVolume {
    /// `ModelObject::translate` (`Model.cpp:1952-1962`) for one volume: adds
    /// the shift to the volume transformation offset.
    pub(crate) fn translate(&mut self, shift: Point3d) {
        self.transform = self.transform.pretranslated(shift);
    }
}

impl Project {
    /// Appends the fresh object `load_mesh_object` builds from one primitive
    /// mesh: the mesh is centered once more by the object translate, leaving a
    /// centered mesh at identity; the object carries `extruder = 1` and one
    /// identity instance placed later by the caller.
    pub(crate) fn add_primitive_object(
        &mut self,
        name: &str,
        vertices: Vec<[f32; 3]>,
        triangles: Vec<[u32; 3]>,
        identify_id: u32,
    ) -> usize {
        let object_id = self.allocate_object_id();
        let volume_id = self.allocate_volume_ids(1);
        let center = mesh_center(&vertices);
        let mut volume = ProjectVolume::indexed_volume_named(
            vertices,
            triangles,
            "",
            (name, ProjectVolumeType::ModelPart),
            volume_id,
        );
        volume.translate(Point3d::new(-center[0], -center[1], -center[2]));
        volume.reset_live_mesh_preparation();
        let mut object = ProjectObject::new(
            String::new(),
            object_id,
            (
                name.to_owned(),
                String::new(),
                Default::default(),
                RegionOptionOverrides {
                    extruder: Some(OrcaInt(1)),
                    ..Default::default()
                },
            ),
            vec![volume],
            Vec::new(),
        );
        let mut instance = ProjectInstance::new(
            [object_id, 0, identify_id],
            true,
            true,
            Transform3d::IDENTITY,
        );
        instance.set_assemble((Transform3d::IDENTITY, [0.0; 3]));
        object.instances.push(instance.clone());
        object.import_instances.push(instance);
        self.objects.push(object);
        if let Some(model) = self.models.first_mut() {
            model.object_ids.push(object_id);
        }
        self.objects.len() - 1
    }

    /// `ModelInstance::set_assemble_transformation` after a placement: the
    /// assemble frame is the final instance transformation.
    pub(crate) fn set_instance_assemble(
        &mut self,
        object: usize,
        instance: usize,
        transform: Transform3d,
    ) {
        let object = &mut self.objects[object];
        object.instances[instance].set_assemble((transform, [0.0; 3]));
        if let Some(imported) = object.import_instances.get_mut(instance) {
            imported.set_assemble((transform, [0.0; 3]));
        }
    }
}

fn mesh_center(vertices: &[[f32; 3]]) -> [f64; 3] {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for vertex in vertices {
        for (axis, value) in vertex.iter().enumerate() {
            min[axis] = min[axis].min(f64::from(*value));
            max[axis] = max[axis].max(f64::from(*value));
        }
    }
    std::array::from_fn(|axis| (min[axis] + max[axis]) * 0.5)
}

impl Project {
    /// `ObjectList::load_generic_subobject` (`GUI_ObjectList.cpp:2645-2753`)
    /// on the model: center the volume, place it from the selected instance's
    /// box, set its name/extruder/built-in provenance, stable sort volumes and
    /// apply the first instance transform to all volumes.
    pub(crate) fn add_primitive_part(
        &mut self,
        (object, instance): (usize, usize),
        name: &str,
        (vertices, triangles): (Vec<[f32; 3]>, Vec<[u32; 3]>),
        (volume_type, precise_seam): (ProjectVolumeType, Option<crate::project::PreciseSeamType>),
    ) -> Result<usize, crate::SliceError> {
        let object_item = self.objects.get(object).ok_or_else(|| {
            crate::SliceError::InvalidInput(format!("there is no object {object}"))
        })?;
        if instance >= object_item.instances.len() {
            return Err(crate::SliceError::InvalidInput(format!(
                "no instance {instance} of object {object}"
            )));
        }
        let selected = object_item.instances[instance].transform();
        let instance_bb = model_part_box(self, object, selected);
        let instance0 = self.objects[object].instances[0].transform();
        let original_center = translation(instance0);
        let instance_offset = translation(selected);
        let linear_inverse = selected
            .without_translation()
            .try_inverse_affine()
            .unwrap_or(Transform3d::IDENTITY);
        let volume_id = self.allocate_volume_ids(1);
        let mut volume = ProjectVolume::indexed_volume_named(
            vertices,
            triangles,
            "",
            (name, volume_type),
            volume_id,
        );
        volume.set_precise_seam(precise_seam);
        let mesh_size = mesh_bounds(&volume);
        let world_offset = [
            instance_bb.1[0] + 0.5 * mesh_size[0] - instance_offset[0],
            instance_bb.0[1] + 0.5 * mesh_size[1] - instance_offset[1],
            instance_bb.0[2] + 0.5 * mesh_size[2] - instance_offset[2],
        ];
        let local_offset = linear_inverse.transform_point(Point3d::new(
            world_offset[0],
            world_offset[1],
            world_offset[2],
        ));
        volume.transform = linear_inverse.pretranslated(local_offset);
        let extruder = if volume_type == ProjectVolumeType::ModelPart {
            self.objects[object].filament().unwrap_or(0)
        } else {
            0
        };
        volume.region_overrides.extruder = Some(OrcaInt(extruder));
        volume.source_provenance.is_from_builtin_objects = true;
        self.objects[object].volumes.push(volume);
        if self.objects[object].volumes.len() > 1 {
            self.objects[object]
                .volumes
                .sort_by_key(super::assemble::merge::volume_sort_key);
        }
        let volume_index = self.objects[object]
            .volumes
            .iter()
            .position(|item| item.id == volume_id)
            .expect("the added volume is present");
        // apply_object_instance_transfrom_to_all_volumes(model_object, true)
        let assemble_matrix = self.objects[object].instances[0]
            .assemble()
            .map_or(Transform3d::IDENTITY, |(matrix, _)| matrix);
        let assemble_offset = self.objects[object].instances[0]
            .assemble()
            .map_or([0.0; 3], |(_, offset)| offset);
        let assemble = assemble_matrix.then(linear_inverse);
        self.objects[object].instances[0].set_assemble((assemble, assemble_offset));
        for volume in &mut self.objects[object].volumes {
            volume.transform = instance0.then(volume.transform);
        }
        self.objects[object].instances[0].transform = Transform3d::IDENTITY;
        self.objects[object].ensure_on_bed();
        for volume in &mut self.objects[object].volumes {
            volume.translate(Point3d::new(
                -original_center[0],
                -original_center[1],
                -original_center[2],
            ));
        }
        for instance in &mut self.objects[object].instances {
            instance.transform = instance.transform.pretranslated(Point3d::new(
                original_center[0],
                original_center[1],
                original_center[2],
            ));
        }
        self.objects[object].import_instances = self.objects[object].instances.clone();
        for volume in &mut self.objects[object].volumes {
            volume.reset_live_mesh_preparation();
        }
        Ok(volume_index)
    }
}

fn translation(transform: Transform3d) -> [f64; 3] {
    let m = transform.as_matrix();
    [m[0][3], m[1][3], m[2][3]]
}

fn model_part_box(project: &Project, object: usize, instance: Transform3d) -> ([f64; 3], [f64; 3]) {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for volume in project.objects[object]
        .volumes
        .iter()
        .filter(|volume| volume.volume_type == ProjectVolumeType::ModelPart)
    {
        let matrix = instance.then(volume.transform);
        for vertex in volume.mesh.vertices() {
            let point = matrix.transform_point(*vertex);
            for (axis, value) in [point.x, point.y, point.z].into_iter().enumerate() {
                min[axis] = min[axis].min(value);
                max[axis] = max[axis].max(value);
            }
        }
    }
    if min[0].is_finite() {
        (min, max)
    } else {
        ([0.0; 3], [0.0; 3])
    }
}

fn mesh_bounds(volume: &ProjectVolume) -> [f64; 3] {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for vertex in volume.mesh.vertices() {
        for (axis, value) in [vertex.x, vertex.y, vertex.z].into_iter().enumerate() {
            min[axis] = min[axis].min(value);
            max[axis] = max[axis].max(value);
        }
    }
    std::array::from_fn(|axis| max[axis] - min[axis])
}
