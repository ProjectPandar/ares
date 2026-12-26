use super::super::{SavedModel, invalid};
use crate::{SliceError, SlicedArchive};

// PrintApply.cpp:193-225 groups printable copies by transform. For saved
// projects and arranged inputs, the plate records include the geometrically
// assigned instances and omit instances outside every plate
// (PartPlate.cpp:7490-7544). For an unarranged fresh STL (`--arrange 0`),
// OrcaSlicer.cpp:4699 skips plate assignment so `plate_instances` stays empty
// while every model object is sliced.
pub(super) fn check_instances(
    archive: &SlicedArchive,
    model: &SavedModel,
    full_saved_cli_slice: bool,
) -> Result<(), SliceError> {
    let mismatch = || invalid("captured plate does not match model objects");
    let mut counts = vec![0; model.objects.len()];
    for object in &archive.objects {
        *counts.get_mut(object.model_index).ok_or_else(mismatch)? += object.identify_ids.len();
    }
    for instance in archive.plate_instances.iter().filter(|i| i.skipped) {
        *counts.get_mut(instance.model_index).ok_or_else(mismatch)? += 1;
    }
    if !full_saved_cli_slice && archive.plate_instances.is_empty() {
        return if counts.contains(&0) {
            Err(mismatch())
        } else {
            Ok(())
        };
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
