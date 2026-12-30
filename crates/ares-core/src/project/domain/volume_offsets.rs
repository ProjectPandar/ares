//! Single-volume offset redistribution (`Format/bbs_3mf.cpp:2337-2358`).

use super::{Point3d, ProjectObject};

pub(crate) fn normalize_volume_offsets(objects: &mut [ProjectObject]) {
    let origin = Point3d::new(0.0, 0.0, 0.0);
    for object in objects.iter_mut() {
        let [volume] = object.volumes.as_mut_slice() else {
            continue;
        };
        let volume_offset = volume.transform.transform_point(origin);
        let first = object.instances[0].transform;
        let world_volume = first.translated(volume_offset).transform_point(origin);
        let world_instance = first.transform_point(origin);
        let world_volume = [world_volume.x, world_volume.y, world_volume.z];
        let world_instance = [world_instance.x, world_instance.y, world_instance.z];
        let difference = (0..3)
            .map(|axis| (world_volume[axis] - world_instance[axis]).powi(2))
            .sum::<f64>();
        let volume_norm = world_volume
            .into_iter()
            .map(|value| value * value)
            .sum::<f64>();
        let instance_norm = world_instance
            .into_iter()
            .map(|value| value * value)
            .sum::<f64>();
        if difference <= 1e-24 * volume_norm.min(instance_norm) {
            continue;
        }
        for instance in object
            .instances
            .iter_mut()
            .chain(&mut object.import_instances)
        {
            instance.transform = instance.transform.translated(volume_offset);
        }
        volume.transform = volume.transform.without_translation();
        volume.mesh_preparation.clear_offset(volume.transform);
    }
    stamp_default_source_indices(objects);
}

// Format/bbs_3mf.cpp:2360-2374 fills unset source indices in load order
// before any later arrangement reorders `model.objects`.
fn stamp_default_source_indices(objects: &mut [ProjectObject]) {
    for (object_index, object) in objects.iter_mut().enumerate() {
        for (volume_index, volume) in object.volumes.iter_mut().enumerate() {
            if !volume.source_provenance.input_file.is_empty()
                || volume.volume_type() != super::ProjectVolumeType::ModelPart
            {
                continue;
            }
            if volume.source_provenance.volume_index == -1 {
                volume.source_provenance.volume_index = volume_index as i32;
            }
            if volume.source_provenance.object_index == -1 {
                volume.source_provenance.object_index = object_index as i32;
            }
        }
    }
}
