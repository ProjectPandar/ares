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
            .map(|(model_index, instance_index, identify_id)| PlateInstance {
                object_id: project.objects()[model_index].id(),
                model_index,
                instance_index,
                transform: project.objects()[model_index].instances()[instance_index as usize]
                    .transform(),
                identify_id,
                name: name(
                    project.objects()[model_index].name(),
                    model_index,
                    instance_index,
                ),
            })
            .collect());
    }

    let mut instances = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        for (ordinal, copy) in schedule.instances[index].iter().enumerate() {
            instances.push(PlateInstance {
                object_id: project.objects()[object.model_index].id(),
                model_index: object.model_index,
                instance_index: copy.source_instance as u32,
                transform: project.objects()[object.model_index].instances()[copy.source_instance]
                    .transform(),
                identify_id: copy.label_id,
                name: name(&object.name, index, ordinal as u32),
            });
        }
    }
    instances.sort_by_key(|instance| (instance.model_index, instance.instance_index));
    Ok(instances)
}
