//! `ParameterUtils.cpp:11-35`: other-layer print sequence items.

use crate::{OrcaInt, ProjectSettings, SliceError};

pub(super) fn rows(
    settings: &ProjectSettings,
    plate_index: u32,
) -> Result<Vec<&[OrcaInt]>, SliceError> {
    let print = &settings.project.print;
    let configured = &print.other_layers_print_sequence.0;
    let count = print.other_layers_print_sequence_nums.0;
    if count == 0 || configured.is_empty() {
        return Ok(Vec::new());
    }
    if count < 0 {
        return Err(SliceError::slicing(
            settings,
            plate_index,
            "vector::reserve",
            super::export_started(settings),
        ));
    }
    let count = count as usize;
    let width = configured.len() / count;
    if width < 2 {
        return Err(SliceError::slicing(
            settings,
            plate_index,
            "cannot create std::vector larger than max_size()",
            super::export_started(settings),
        ));
    }
    Ok(configured.chunks_exact(width).take(count).collect())
}
