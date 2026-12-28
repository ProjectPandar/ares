//! `ParameterUtils.cpp:11-35`: other-layer print sequence items.

use crate::{OrcaInt, ProjectSettings, SliceError};

pub(super) fn rows(
    _settings: &ProjectSettings,
    _plate_index: u32,
) -> Result<Vec<&[OrcaInt]>, SliceError> {
    let print = &_settings.project.print;
    Ok(rows_of(
        print.other_layers_print_sequence_nums.0,
        &print.other_layers_print_sequence.0,
    ))
}

/// `ParameterUtils.cpp:11-38` (v2.5.5): a non-positive count, an empty sequence, a non-divisible
/// length, or a group shorter than `begin`, `end`, and one extruder gives no custom sequence.
pub(super) fn rows_of<'a>(count: i32, configured: &'a [OrcaInt]) -> Vec<&'a [OrcaInt]> {
    if count <= 0 || configured.is_empty() {
        return Vec::new();
    }
    let count = count as usize;
    if !configured.len().is_multiple_of(count) {
        return Vec::new();
    }
    let width = configured.len() / count;
    if width < 3 {
        return Vec::new();
    }
    configured.chunks_exact(width).take(count).collect()
}
