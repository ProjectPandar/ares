//! Volume transforms and multipart merge (`Model.cpp:926-974`, Plater load order).

pub(crate) use super::super::shared_mesh::scale_shared_volume;
use crate::{Point3d, Project, ProjectObject, ProjectVolume, Transform3d};

use super::normalize_identity;

pub(crate) fn scale_objects_for_unit(
    project: &mut Project,
    factor: f32,
    only_small: bool,
    threshold: f64,
) {
    for object_index in 0..project.objects.len() {
        if only_small
            && f64::from(super::object_volume(&project.objects[object_index])) >= threshold
        {
            continue;
        }
        for volume_index in 0..project.objects[object_index].volumes.len() {
            scale_shared_volume(&mut project.objects, object_index, volume_index, factor);
        }
    }
}

pub(crate) fn detach_all_meshes(project: &mut Project) {
    for object in &mut project.objects {
        for volume in &mut object.volumes {
            volume.detach_mesh_geometry();
        }
    }
}

pub(crate) fn center_raw_volumes(volumes: &mut [ProjectVolume]) {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for volume in &*volumes {
        for vertex in volume.mesh.vertices() {
            let point = volume.transform.transform_point(*vertex);
            let values = [point.x, point.y, point.z];
            for axis in 0..3 {
                min[axis] = min[axis].min(values[axis]);
                max[axis] = max[axis].max(values[axis]);
            }
        }
    }
    if !min[0].is_finite() {
        return;
    }
    let shift = Point3d::new(
        -(min[0] + max[0]) * 0.5,
        -(min[1] + max[1]) * 0.5,
        -(min[2] + max[2]) * 0.5,
    );
    if shift.x == 0.0 && shift.y == 0.0 && shift.z == 0.0 {
        return;
    }
    for volume in volumes {
        volume.transform = volume.transform.pretranslated(shift);
    }
}

pub(crate) fn merge_multipart(project: &mut Project) {
    if project.objects.len() < 2 {
        return;
    }
    let first = &project.objects[0];
    let path = first.source_model_path.clone();
    let name = path
        .rsplit_once('.')
        .map_or(path.as_str(), |(stem, _)| stem)
        .to_owned();
    let mut volumes = Vec::new();
    for object in &project.objects {
        for (counter, volume) in (1u32..).zip(&object.volumes) {
            let mut copy = volume.clone();
            copy.detach_mesh_geometry();
            copy.name = if counter > 1 {
                format!("{}_{}", object.name, counter)
            } else {
                object.name.clone()
            };
            let mut transform = copy.transform;
            if let [Some(x), Some(y), Some(z)] = copy.source_provenance.offset {
                let matrix = transform.to_column_major();
                let current = Point3d::new(matrix[12], matrix[13], matrix[14]);
                let delta = Point3d::new(x - current.x, y - current.y, z - current.z);
                transform = transform.pretranslated(delta);
            }
            copy.transform = transform;
            if copy.filament().is_none()
                && let Some(slot) = object.filament()
            {
                copy.set_filament(Some(slot));
            }
            append_volume_copies(&mut volumes, copy, object, transform);
        }
    }
    let object = ProjectObject::new(
        path,
        1,
        (name, String::new(), Default::default(), Default::default()),
        volumes,
        Vec::new(),
    );
    project.objects.clear();
    project.objects.push(object);
    normalize_identity(&mut project.objects, &mut project.models);
}

fn append_volume_copies(
    volumes: &mut Vec<ProjectVolume>,
    copy: ProjectVolume,
    object: &ProjectObject,
    transform: Transform3d,
) {
    if object.instances.is_empty() {
        volumes.push(copy);
        return;
    }
    for instance in &object.instances {
        let mut placed = copy.clone();
        placed.detach_mesh_geometry();
        placed.transform = instance.transform.then(transform);
        volumes.push(placed);
    }
}
