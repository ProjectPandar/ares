use crate::{
    Point3d, Project, ProjectInstance, SliceError, Transform3d,
    project::model_file::{ModelFileDecisions, ModelFileInfo, ModelUnitHint, ModelUnitScale},
};

use super::{
    center_raw_volumes, detach_all_meshes, merge_multipart, normalize_identity,
    scale_objects_for_unit,
};

/// Applies the read-time preparation shared by a single file and the
/// multi-file Add Models merge: preferred orientation, unit conversion and
/// per-file multipart merging, before centering/grounding/placement.
pub(crate) fn prepare_raw(
    mut project: Project,
    info: &ModelFileInfo,
    decisions: ModelFileDecisions,
    preferred_orientation_deg: f64,
) -> Project {
    let angle = preferred_orientation_deg.to_radians();
    for object in &mut project.objects {
        object.rotate_volumes_and_recenter([0.0, 0.0, angle]);
    }
    if info.use_inches {
        scale_objects_for_unit(&mut project, 25.4, false, 0.0);
    } else if let Some(scale) = decisions.unit_scale {
        let (factor, threshold, hint) = match scale {
            ModelUnitScale::Meters => (1000.0_f32, 0.008_f64, ModelUnitHint::Meters),
            ModelUnitScale::Inches => (25.4_f32, 8.0_f64, ModelUnitHint::Inches),
        };
        if info.unit_hint == Some(hint) {
            scale_objects_for_unit(&mut project, factor, true, threshold);
        }
    }
    if decisions.merge_multipart && info.multipart {
        merge_multipart(&mut project);
    }
    project
}

pub(crate) fn finish(
    project: Project,
    info: &ModelFileInfo,
    decisions: ModelFileDecisions,
    preferred_orientation_deg: f64,
    bed_center: [f64; 2],
) -> Result<Project, SliceError> {
    let mut project = prepare_raw(project, info, decisions, preferred_orientation_deg);
    if !info.must_not_center {
        for object in &mut project.objects {
            center_raw_volumes(&mut object.volumes);
        }
    }
    for object in &mut project.objects {
        if !object.instances.is_empty() {
            crate::project::domain::placement::ground_object(object);
        }
    }
    let mut next_label = 1u32;
    let mut new_instances = Vec::new();
    for (object_index, object) in project.objects.iter_mut().enumerate() {
        if object.instances.is_empty() {
            center_raw_volumes(&mut object.volumes);
            let id = object.id;
            let instance =
                ProjectInstance::new([id, 0, next_label], true, true, Transform3d::IDENTITY);
            next_label += 1;
            object.instances.push(instance.clone());
            object.import_instances.push(instance);
            crate::project::domain::placement::ground_object(object);
            new_instances.push((object_index, object.instances.len() - 1));
        } else {
            crate::project::domain::placement::ground_object(object);
        }
    }
    for (object_index, instance_index) in new_instances {
        let offset = project.objects[object_index].instances[instance_index]
            .transform
            .to_column_major();
        let transform = Transform3d::IDENTITY.pretranslated(Point3d::new(
            bed_center[0],
            bed_center[1],
            offset[14],
        ));
        let instance = &mut project.objects[object_index].instances[instance_index];
        instance.transform = transform;
        let instance = instance.clone();
        project.objects[object_index].import_instances[instance_index] = instance;
    }
    normalize_identity(&mut project.objects, &mut project.models);
    for object in &mut project.objects {
        for volume in &mut object.volumes {
            volume.reset_live_mesh_preparation();
        }
    }
    detach_all_meshes(&mut project);
    let instances = project
        .objects
        .iter()
        .flat_map(|object| {
            object.instances.iter().map(|instance| {
                [
                    instance.object_id,
                    instance.instance_id,
                    instance.labeled_id(),
                ]
            })
        })
        .collect();
    project.plates = vec![crate::PlateMetadata::new(1, instances)];
    Ok(project)
}
