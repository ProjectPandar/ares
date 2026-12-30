//! Compatibility entry for the measure tool's scale operation; the scale math lives in
//! `transform::scale::scale_relative` (`Selection.cpp:1635-1706`).

use std::collections::BTreeSet;

use super::{SelectionKey, SelectionMode};
use crate::{Project, SliceError};

/// `keys` are `(object, instance, volume)` triples (the measure tool's `VolumeKey`); they are
/// passed to the one selection scale implementation in object, part, instance order.
pub(crate) fn scale_selection(
    project: &mut Project,
    mode: SelectionMode,
    keys: &BTreeSet<(usize, usize, usize)>,
    relative: [f64; 3],
) -> Result<(), SliceError> {
    let keys: Vec<SelectionKey> = keys
        .iter()
        .map(|&(object, instance, volume)| SelectionKey {
            object,
            volume,
            instance,
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    super::transform::scale_relative(project, mode, &keys, relative)
}
