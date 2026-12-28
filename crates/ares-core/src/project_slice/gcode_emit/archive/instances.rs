use super::{ArchiveSource, footprint, layers};
use crate::{Project, SliceError, SlicedArchiveObject, gcode_processor::PlateInstance};

pub(super) fn capture(
    project: &Project,
    objects: &[SlicedArchiveObject],
    schedule: &layers::Schedule,
    source: ArchiveSource,
    use_gcode_name: bool,
) -> Result<Vec<PlateInstance>, SliceError> {
    let name = |object: &str, index: usize, copy: u32| {
        if use_gcode_name {
            footprint::instance_name(object, index as u32, copy)
        } else {
            object.to_owned()
        }
    };
    if matches!(
        source,
        ArchiveSource::Saved {
            plate_members: true,
            ..
        }
    ) {
        // bbs_3mf.cpp:8823-8873 numbers objects and copies in plate order.
        // All instances belong to this single plate, so source ordinals apply.
        let members = crate::project::export::sliced_plate_instances(project)?;
        return Ok(members
            .into_iter()
            .map(|(model_index, instance_index, identify_id)| {
                let object = &project.objects()[model_index];
                let instance = &object.instances()[instance_index as usize];
                PlateInstance {
                    model_index,
                    instance_index,
                    transform: instance.transform(),
                    identify_id,
                    name: name(object.name(), model_index, instance_index),
                    skipped: instance.skipped(),
                }
            })
            .collect());
    }

    let mut instances = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        for copy in &schedule.instances[index] {
            instances.push(PlateInstance {
                model_index: object.model_index,
                instance_index: copy.source_instance as u32,
                transform: project.objects()[object.model_index].instances()[copy.source_instance]
                    .transform(),
                identify_id: copy.label_id,
                name: object.name.clone(),
                skipped: false,
            });
        }
    }
    for (model_index, object) in project.objects().iter().enumerate() {
        for (instance_index, instance) in object.instances().iter().enumerate() {
            if instance.skipped() {
                instances.push(PlateInstance {
                    model_index,
                    instance_index: instance_index as u32,
                    transform: instance.transform(),
                    identify_id: instance
                        .saved_identify_id()
                        .unwrap_or_else(|| instance.labeled_id()),
                    name: object.name().to_owned(),
                    skipped: true,
                });
            }
        }
    }
    instances.sort_by_key(|instance| (instance.model_index, instance.instance_index));
    // bbs_3mf.cpp:8823-8873 numbers the plate's objects and their copies in this order.
    let objects = instances.chunk_by_mut(|left, right| left.model_index == right.model_index);
    for (ordinal, copies) in objects.enumerate() {
        for (copy, instance) in copies.iter_mut().enumerate() {
            instance.name = name(&instance.name, ordinal, copy as u32);
        }
    }
    Ok(instances)
}
