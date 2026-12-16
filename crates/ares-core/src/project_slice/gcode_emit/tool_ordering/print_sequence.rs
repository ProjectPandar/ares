//! `ParameterUtils.cpp:11-35`: other-layer print sequence items.

use crate::{OrcaInt, ProjectSettings, SliceError};

pub(super) fn rows<'a>(
    settings: &'a ProjectSettings,
    plate_index: u32,
) -> Result<Vec<&'a [OrcaInt]>, SliceError> {
    let print = &settings.project.print;
    let configured = &print.other_layers_print_sequence.0;
    let count = print.other_layers_print_sequence_nums.0;
    if count == 0 || configured.is_empty() {
        return Ok(Vec::new());
    }
    if count < 0 {
        return Err(slicing_failure(settings, plate_index, "vector::reserve"));
    }
    let count = count as usize;
    let width = configured.len() / count;
    if width < 2 {
        return Err(slicing_failure(
            settings,
            plate_index,
            "cannot create std::vector larger than max_size()",
        ));
    }
    Ok(configured.chunks_exact(width).take(count).collect())
}

pub(super) fn slicing_failure(
    settings: &ProjectSettings,
    plate_index: u32,
    message: &str,
) -> SliceError {
    SliceError::Slicing {
        message: message.into(),
        plate_index,
        layer_height: f64::from(settings.process.object.layer_height.0 as f32),
        wall_loops: settings.process.region.wall_loops.0,
        sparse_infill_density: f64::from(settings.process.region.sparse_infill_density.0 as f32),
    }
}
