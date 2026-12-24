//! Clipboard part snapshots and volume paste/erase (`Selection.cpp:2113-2186`,
//! `:3224-3291`, `:1893-1996`; `ModelObject::sort_volumes`, `Model.cpp:1514-1552`).

use super::{Point3d, Project, ProjectObject, ProjectVolume, ProjectVolumeType, Transform3d};
use crate::{SliceError, project::PreciseSeamType};

#[derive(Clone, Copy)]
struct Bounds {
    min: [f64; 3],
    max: [f64; 3],
    valid: bool,
}

impl Bounds {
    fn empty() -> Self {
        Self {
            min: [f64::INFINITY; 3],
            max: [f64::NEG_INFINITY; 3],
            valid: false,
        }
    }

    fn merge_point(&mut self, point: Point3d) {
        let values = [point.x, point.y, point.z];
        for (axis, value) in values.into_iter().enumerate() {
            self.min[axis] = self.min[axis].min(value);
            self.max[axis] = self.max[axis].max(value);
        }
        self.valid = true;
    }

    fn merge(&mut self, other: &Self) {
        if !other.valid {
            return;
        }
        for axis in 0..3 {
            self.min[axis] = self.min[axis].min(other.min[axis]);
            self.max[axis] = self.max[axis].max(other.max[axis]);
        }
        self.valid = true;
    }

    fn center(self) -> [f64; 3] {
        std::array::from_fn(|axis| 0.5 * (self.min[axis] + self.max[axis]))
    }

    fn size(self) -> [f64; 3] {
        std::array::from_fn(|axis| self.max[axis] - self.min[axis])
    }
}

fn offset(transform: Transform3d) -> [f64; 3] {
    let rows = transform.as_matrix();
    [rows[0][3], rows[1][3], rows[2][3]]
}

fn with_offset(transform: Transform3d, offset: [f64; 3]) -> Transform3d {
    let mut rows = *transform.as_matrix();
    for axis in 0..3 {
        rows[axis][3] = offset[axis];
    }
    Transform3d::from_rows(rows)
}

fn linear_approx(left: Transform3d, right: Transform3d) -> bool {
    let left = left.as_matrix();
    let right = right.as_matrix();
    (0..3).all(|row| (0..3).all(|column| (left[row][column] - right[row][column]).abs() <= 1e-9))
}

fn transformed_mesh_box(volume: &ProjectVolume) -> Bounds {
    let mut local = Bounds::empty();
    for vertex in volume.mesh.vertices() {
        local.merge_point(*vertex);
    }
    if !local.valid {
        return local;
    }
    let mut transformed = Bounds::empty();
    for x in [local.min[0], local.max[0]] {
        for y in [local.min[1], local.max[1]] {
            for z in [local.min[2], local.max[2]] {
                transformed.merge_point(volume.transform.transform_point(Point3d::new(x, y, z)));
            }
        }
    }
    transformed
}

fn instance_mesh_box(object: &ProjectObject, instance: usize) -> Bounds {
    let transform = object.instances[instance].transform;
    let mut bounds = Bounds::empty();
    for volume in object
        .volumes
        .iter()
        .filter(|volume| volume.volume_type == ProjectVolumeType::ModelPart)
    {
        let matrix = transform.then(volume.transform);
        for vertex in volume.mesh.vertices() {
            bounds.merge_point(matrix.transform_point(*vertex));
        }
    }
    bounds
}

fn total_volume_box(source: &ProjectObject) -> Bounds {
    let mut bounds = Bounds::empty();
    for volume in &source.volumes {
        bounds.merge(&transformed_mesh_box(volume));
    }
    bounds
}

fn volume_sort_key(volume: &ProjectVolume) -> u8 {
    if let Some(seam) = volume.precise_seam {
        return match seam {
            PreciseSeamType::Center | PreciseSeamType::Left | PreciseSeamType::Right => 6,
            PreciseSeamType::Enforced | PreciseSeamType::Blocked | PreciseSeamType::Neutral => 9,
        };
    }
    match volume.volume_type {
        ProjectVolumeType::ModelPart => 0,
        ProjectVolumeType::NegativeVolume => 1,
        ProjectVolumeType::ParameterModifier => 2,
        ProjectVolumeType::SupportBlocker => 3,
        ProjectVolumeType::SupportEnforcer => 4,
    }
}

impl Project {
    /// `Selection::copy_to_clipboard` in Volume mode: the source object with only the selected
    /// volumes of the first selected instance, copied with its selected instances.
    pub(crate) fn clipboard_volumes(
        &self,
        source: usize,
        instances: &[usize],
        volumes: &[usize],
    ) -> ProjectObject {
        let mut copied = self.clipboard_object(source, instances);
        copied.volumes = volumes
            .iter()
            .map(|&index| self.objects[source].volumes[index].clone())
            .collect();
        copied.import_instances = copied.instances.clone();
        copied
    }

    /// `Selection::paste_volumes_from_clipboard` (`Selection.cpp:3224-3291`): append the
    /// clipboard object's volumes to the destination object/instance, applying the offset
    /// formula for another object or another instance linear matrix, then sort volumes
    /// (`ModelObject::sort_volumes(true)`).
    pub(crate) fn paste_clipboard_volumes(
        &mut self,
        destination: usize,
        instance: usize,
        source: &ProjectObject,
    ) -> Result<(), SliceError> {
        let destination_object = self
            .objects
            .get(destination)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {destination}")))?;
        let destination_instance = destination_object.instances.get(instance).ok_or_else(|| {
            SliceError::InvalidInput(format!("no instance {instance} of object {destination}"))
        })?;
        let source_instance = source.instances.first().ok_or_else(|| {
            SliceError::InvalidInput("clipboard part object has no instance".to_owned())
        })?;
        let from_same_object = source.source_model_path == destination_object.source_model_path
            && linear_approx(source_instance.transform, destination_instance.transform);
        let shift = if from_same_object || source.volumes.is_empty() {
            None
        } else {
            let total = total_volume_box(source);
            let destination_box = instance_mesh_box(destination_object, instance);
            let inverse = destination_instance
                .transform
                .without_translation()
                .try_inverse_affine()
                .ok_or_else(|| {
                    SliceError::InvalidInput(
                        "destination instance transform is singular".to_owned(),
                    )
                })?;
            let center = total.center();
            let size = total.size();
            let world_point = [
                destination_box.max[0] + 0.5 * size[0],
                destination_box.min[1] + 0.5 * size[1],
                destination_box.min[2] + 0.5 * size[2],
            ];
            let destination_offset = offset(destination_instance.transform);
            let delta = [
                world_point[0] - destination_offset[0],
                world_point[1] - destination_offset[1],
                world_point[2] - destination_offset[2],
            ];
            let local = inverse.transform_point(Point3d::new(delta[0], delta[1], delta[2]));
            Some([
                local.x - center[0],
                local.y - center[1],
                local.z - center[2],
            ])
        };
        let mut appended = Vec::with_capacity(source.volumes.len());
        for source_volume in &source.volumes {
            let mut volume = source_volume.clone();
            volume.id = self.allocate_volume_ids(1);
            if let Some(shift) = shift {
                let old = offset(volume.transform);
                volume.transform = with_offset(
                    volume.transform,
                    [old[0] + shift[0], old[1] + shift[1], old[2] + shift[2]],
                );
            }
            appended.push(volume);
        }
        let destination_object = &mut self.objects[destination];
        destination_object.volumes.extend(appended);
        destination_object.volumes.sort_by_key(volume_sort_key);
        Ok(())
    }

    /// `ModelObject::delete_volume` with the `del_subobject_from_object` last-solid guard
    /// (`GUI_ObjectList.cpp:3013-3021`).
    pub(crate) fn delete_volume(&mut self, object: usize, volume: usize) -> Result<(), SliceError> {
        let item = self
            .objects
            .get_mut(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
        let selected = item.volumes.get(volume).ok_or_else(|| {
            SliceError::InvalidInput(format!("there is no volume {volume} of object {object}"))
        })?;
        let solid_count = item
            .volumes
            .iter()
            .filter(|candidate| candidate.volume_type == ProjectVolumeType::ModelPart)
            .count();
        if selected.volume_type == ProjectVolumeType::ModelPart && solid_count == 1 {
            return Err(SliceError::InvalidInput(
                "Deleting the last solid part is not allowed.".to_owned(),
            ));
        }
        item.volumes.remove(volume);
        Ok(())
    }
}
