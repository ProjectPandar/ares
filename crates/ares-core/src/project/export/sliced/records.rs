use super::super::{SavedModel, invalid};
use crate::{SliceError, SlicedArchive};

// PrintApply.cpp:193-225 groups printable copies by transform. The plate
// records include the geometrically assigned instances of the plate and
// omit instances that lie outside every plate (PartPlate.cpp:7490-7544).
pub(super) fn check_instances(
    archive: &SlicedArchive,
    model: &SavedModel,
) -> Result<(), SliceError> {
    let mismatch = || invalid("captured plate does not match model objects");
    let mut counts = vec![0; model.objects.len()];
    for object in &archive.objects {
        *counts.get_mut(object.model_index).ok_or_else(mismatch)? += object.identify_ids.len();
    }
    for instance in archive.plate_instances.iter().filter(|i| i.skipped) {
        *counts.get_mut(instance.model_index).ok_or_else(mismatch)? += 1;
    }
    let mut expected = vec![0; model.objects.len()];
    let mut previous = None;
    for member in &archive.plate_instances {
        let key = (member.model_index, member.instance_index);
        if previous.is_some_and(|prev| key <= prev) {
            return Err(mismatch());
        }
        previous = Some(key);
        let instance = model
            .objects
            .get(member.model_index)
            .and_then(|object| object.instances.get(member.instance_index as usize))
            .ok_or_else(mismatch)?;
        if instance.printable {
            expected[member.model_index] += 1;
        }
    }
    if counts != expected {
        return Err(mismatch());
    }
    Ok(())
}
