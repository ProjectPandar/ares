use super::super::invalid;
use crate::{SliceError, SlicedArchiveObject};

fn mismatch() -> SliceError {
    invalid("captured plate does not match model objects")
}

// Instances sharing a transformation but not their whole transform are
// separate PrintObjects (PrintObject.cpp:881-884), so one model object can
// appear as several archive entries; merge their copies in order. When
// `expected` is given, the merged count must equal the saved instance count.
pub(super) fn check_identify_ids(
    objects: &[SlicedArchiveObject],
    model_count: usize,
    expected: Option<&[usize]>,
) -> Result<(), SliceError> {
    let mut identify_ids: Vec<Option<Vec<u32>>> = vec![None; model_count];
    for object in objects {
        let id = identify_ids
            .get_mut(object.model_index)
            .ok_or_else(mismatch)?;
        id.get_or_insert_with(Vec::new)
            .extend(object.identify_ids.iter().copied());
    }
    if identify_ids
        .iter()
        .any(|ids| ids.as_ref().is_none_or(Vec::is_empty))
    {
        return Err(mismatch());
    }
    if let Some(expected) = expected
        && identify_ids
            .iter()
            .zip(expected)
            .any(|(ids, count)| ids.as_ref().is_none_or(|ids| ids.len() != *count))
    {
        return Err(mismatch());
    }
    Ok(())
}

// Instance ordinals in the written records are the source instance indices
// (bbs_3mf.cpp:8828-8845 writes per (object, instance) in instance order),
// not schedule copy positions, so entries sharing a model object sort by
// their source index here.
pub(super) fn sorted_object_ids(
    objects: &[SlicedArchiveObject],
) -> Result<Vec<(usize, u32, u32)>, SliceError> {
    let mut object_ids = Vec::new();
    for object in objects {
        let mut pairs: Vec<(usize, u32)> = if object.instance_indices.is_empty() {
            object
                .identify_ids
                .iter()
                .enumerate()
                .map(|(index, identify_id)| (index, *identify_id))
                .collect()
        } else if object.instance_indices.len() == object.identify_ids.len() {
            object
                .instance_indices
                .iter()
                .copied()
                .zip(object.identify_ids.iter().copied())
                .collect()
        } else {
            return Err(mismatch());
        };
        pairs.sort_by_key(|(index, _)| *index);
        object_ids.extend(
            pairs
                .into_iter()
                .map(|(index, identify_id)| (object.model_index, index as u32, identify_id)),
        );
    }
    object_ids.sort_by(|left, right| left.0.cmp(&right.0).then(left.1.cmp(&right.1)));
    Ok(object_ids)
}
