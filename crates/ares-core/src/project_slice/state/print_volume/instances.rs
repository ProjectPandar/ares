use crate::{Project, ProjectVolumeType, SliceError, project::InstancePvs};

/// OrcaSlicer.cpp:6580–6641 checks each crossing and triangle limit in model order.
pub(crate) fn check_instances(
    project: &mut Project,
    limit: i32,
    skip_objects: &[i32],
) -> Result<usize, SliceError> {
    let mut count = 0;
    let mut printable_instances = 0;
    let mut skipped_count = 0;
    let object_count = project.objects().len();
    for object_index in 0..object_count {
        let instance_count = project.objects()[object_index].instances().len();
        for instance_index in 0..instance_count {
            let instance = &project.objects()[object_index].instances()[instance_index];
            let print_volume_state = instance.print_volume_state();
            // Model.hpp:1435 initializes the loaded id to zero.
            let id = instance.saved_identify_id().unwrap_or(0);
            let skipped = skip_objects
                .iter()
                .any(|&skip| u32::try_from(skip).ok() == Some(id));
            if skipped {
                project.skip_instance(object_index, instance_index);
                skipped_count += usize::from(print_volume_state == InstancePvs::Inside);
                continue;
            }
            match print_volume_state {
                InstancePvs::PartlyOutside => {
                    return Err(SliceError::PartlyOutside(
                        project.objects()[object_index].name().to_owned(),
                    ));
                }
                InstancePvs::FullyOutside => continue,
                InstancePvs::Inside => {}
            }
            printable_instances += 1;
            check_triangles(project, object_index, (limit, &mut count))?;
        }
    }
    if printable_instances == 0 {
        return Err(SliceError::NoPrintableObjectsAfterSkip {
            skipped: skipped_count,
        });
    }
    Ok(count)
}

fn check_triangles(
    project: &Project,
    object_index: usize,
    (limit, count): (i32, &mut usize),
) -> Result<(), SliceError> {
    let parts = project.objects()[object_index]
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart);
    for volume in parts {
        *count += volume.mesh().triangles().len();
        if limit != 0 && (limit < 0 || *count > limit as usize) {
            return Err(SliceError::TriangleCountExceedsLimit {
                count: *count,
                limit,
            });
        }
    }
    Ok(())
}
