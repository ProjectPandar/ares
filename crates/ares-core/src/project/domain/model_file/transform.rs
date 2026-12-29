//! Volume transforms and multipart merge (`Model.cpp:926-974`, Plater load order).

use std::sync::Arc;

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
            scale_shared_volume(project, object_index, volume_index, factor);
        }
    }
}

pub(crate) fn scale_shared_volume(
    project: &mut Project,
    object_index: usize,
    volume_index: usize,
    factor: f32,
) {
    let key = project.objects[object_index].volumes[volume_index]
        .mesh()
        .geometry_identity();
    let mut members = Vec::new();
    for (oi, object) in project.objects.iter().enumerate() {
        for (vi, volume) in object.volumes.iter().enumerate() {
            if volume.mesh().geometry_identity() == key {
                members.push((oi, vi));
            }
        }
    }
    let scaled = {
        let geometry = &project.objects[object_index].volumes[volume_index]
            .mesh
            .geometry;
        let mut geometry = (**geometry).clone();
        geometry.scale(factor);
        Arc::new(geometry)
    };
    for &(oi, vi) in &members {
        let mesh = &mut project.objects[oi].volumes[vi].mesh;
        mesh.geometry = Arc::clone(&scaled);
        mesh.scale_stats_volume(factor);
    }
    let volume = &mut project.objects[object_index].volumes[volume_index];
    let hull = volume.mesh.shared_hull_snapshot();
    if let Some(hull) = hull {
        let mut hull = (*hull).clone();
        for axis in hull.vertices.iter_mut().flatten() {
            *axis *= factor;
        }
        volume.mesh.set_own_hull(Arc::new(hull));
    } else {
        volume.mesh.scale_own_hull(factor);
    }
    let matrix = volume.transform.to_column_major();
    let offset = Point3d::new(matrix[12], matrix[13], matrix[14]);
    let scale = f64::from(factor);
    volume.transform = volume
        .transform
        .without_translation()
        .pretranslated(Point3d::new(
            offset.x * scale,
            offset.y * scale,
            offset.z * scale,
        ));
    volume.mesh_preparation.component = volume.transform;
    match factor {
        1000.0 => volume.source_provenance.converted_from_meters = true,
        25.4 => volume.source_provenance.converted_from_inches = true,
        _ => {}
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
