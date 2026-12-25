use super::super::{SavedModel, invalid};
use crate::{SliceError, SlicedArchive};

// PrintApply.cpp:193-225 groups printable copies by transform. The plate
// records also include the model instances excluded from those groups.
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
    if full_saved_cli_slice {
        for (object, count) in model.objects.iter().zip(counts) {
            if object.instances.iter().filter(|i| i.printable).count() != count {
                return Err(mismatch());
            }
        }
        let expected = model
            .objects
            .iter()
            .enumerate()
            .flat_map(|(index, object)| {
                (0..object.instances.len() as u32).map(move |copy| (index, copy))
            });
        let captured = archive
            .plate_instances
            .iter()
            .map(|i| (i.model_index, i.instance_index));
        if !captured.eq(expected) {
            return Err(mismatch());
        }
    } else if counts.contains(&0) {
        return Err(mismatch());
    }
    Ok(())
}
