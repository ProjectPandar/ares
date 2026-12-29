//! `Object too large` answers (`Plater.cpp:10377-10403`) and mesh scaling.

use crate::{Project, ProjectObject, ProjectVolumeType, project::model_file::ModelTooLarge};

use super::transform::{center_raw_volumes, scale_shared_volume};

/// `Plater::priv::load_model_objects` `Object too large` answers for the
/// current build volume size minus 2 mm (`Plater.cpp:10341,10377-10403`).
pub(crate) fn measure_too_large(project: &Project, bed_size: [f64; 2]) -> Vec<ModelTooLarge> {
    let usable = [bed_size[0] - 2.0, bed_size[1] - 2.0];
    if usable[0] <= 0.0 || usable[1] <= 0.0 {
        return Vec::new();
    }
    let mut result = Vec::new();
    for (object_index, object) in project.objects().iter().enumerate() {
        if object.instances().is_empty() {
            let (min, max) = raw_object_bounds(object);
            if !min[0].is_finite() {
                continue;
            }
            let ratio = ((max[0] - min[0]) / usable[0]).max((max[1] - min[1]) / usable[1]);
            if ratio > 10.0 {
                result.push(ModelTooLarge {
                    object: object_index,
                    instance: 0,
                    ratio,
                    scale_mesh: ratio > 10000.0,
                });
            }
            continue;
        }
        for instance in 0..object.instances().len() {
            let (min, max) = project.instance_bounding_box(object_index, instance);
            let ratio = ((max[0] - min[0]) / usable[0]).max((max[1] - min[1]) / usable[1]);
            if ratio > 10000.0 {
                result.push(ModelTooLarge {
                    object: object_index,
                    instance,
                    ratio,
                    scale_mesh: true,
                });
                break;
            }
            if ratio > 10.0 {
                result.push(ModelTooLarge {
                    object: object_index,
                    instance,
                    ratio,
                    scale_mesh: false,
                });
            }
        }
    }
    result
}

fn raw_object_bounds(object: &ProjectObject) -> ([f64; 3], [f64; 3]) {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for volume in object
        .volumes
        .iter()
        .filter(|volume| volume.volume_type == ProjectVolumeType::ModelPart)
    {
        for vertex in volume.mesh.vertices() {
            let point = volume.transform.transform_point(*vertex);
            let values = [point.x, point.y, point.z];
            for axis in 0..3 {
                min[axis] = min[axis].min(values[axis]);
                max[axis] = max[axis].max(values[axis]);
            }
        }
    }
    (min, max)
}

/// `ModelObject::scale_mesh_after_creation(scale)` (`Model.cpp:2004-2011`):
/// scale every volume geometry and its offset, then recenter the raw volumes.
pub(crate) fn scale_object_mesh(project: &mut Project, object: usize, factor: f32) {
    for volume in &mut project.objects[object].volumes {
        volume.detach_mesh_geometry();
    }
    for volume_index in 0..project.objects[object].volumes.len() {
        scale_shared_volume(project, object, volume_index, factor);
    }
    center_raw_volumes(&mut project.objects[object].volumes);
}
