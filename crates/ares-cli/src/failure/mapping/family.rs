use super::super::{CliFailure, FamilyFailure};
use std::path::Path;

#[cfg(target_os = "linux")]
pub(super) fn for_output(
    output: &Path,
) -> impl Fn(i32, u32, f64, i32, f64, &'static str, String) -> CliFailure + '_ {
    move |return_code, plate_index, layer_height, wall_loops, sparse, error_string, stderr| {
        make(
            return_code,
            (
                output,
                plate_index,
                layer_height,
                wall_loops,
                sparse,
                error_string,
            ),
            stderr,
        )
    }
}

#[cfg(not(target_os = "linux"))]
pub(super) fn for_output(_: &Path) -> impl Fn(i32, String) -> CliFailure {
    make
}

pub(super) fn new_machine_not_supported(output: &Path) -> CliFailure {
    for_output(output)(
        -16,
        #[cfg(target_os = "linux")]
        0,
        #[cfg(target_os = "linux")]
        0.0,
        #[cfg(target_os = "linux")]
        0,
        #[cfg(target_os = "linux")]
        0.0,
        #[cfg(target_os = "linux")]
        "The selected printer is not compatible with the 3mf.",
        String::new(),
    )
}

pub(super) fn no_printable_objects_after_skip(
    output: &Path,
    #[cfg(target_os = "linux")] plate_index: u32,
) -> CliFailure {
    for_output(output)(
        -60,
        #[cfg(target_os = "linux")]
        plate_index,
        #[cfg(target_os = "linux")]
        0.0,
        #[cfg(target_os = "linux")]
        0,
        #[cfg(target_os = "linux")]
        0.0,
        #[cfg(target_os = "linux")]
        "No printable objects to slice after skipping.",
        String::new(),
    )
}

// OrcaSlicer.cpp:5544–5550 reports overflow before slicing, with index zero.
pub(super) fn assembly_arrange_failed(_output: &Path, error: ares_core::SliceError) -> CliFailure {
    CliFailure::admission_error(
        #[cfg(target_os = "linux")]
        _output,
        String::new(),
        -21,
        #[cfg(target_os = "linux")]
        0,
        error.to_string(),
    )
}

pub(super) fn bed_exclude_covers_bed(output: &Path, error: ares_core::SliceError) -> CliFailure {
    let ares_core::SliceError::BedExcludeCoversBed {
        #[cfg(target_os = "linux")]
        plate_index,
        #[cfg(target_os = "linux")]
        layer_height,
        #[cfg(target_os = "linux")]
        wall_loops,
        #[cfg(target_os = "linux")]
        sparse_infill_density,
        ..
    } = error
    else {
        unreachable!("slice error mapping selected the bed exclusion failure");
    };
    for_output(output)(
        -100,
        #[cfg(target_os = "linux")]
        plate_index,
        #[cfg(target_os = "linux")]
        layer_height,
        #[cfg(target_os = "linux")]
        wall_loops,
        #[cfg(target_os = "linux")]
        sparse_infill_density,
        #[cfg(target_os = "linux")]
        "bed exclusion leaves no printable area",
        format!("{error}\n"),
    )
}

pub(super) fn nonfinite_feedrate(output: &Path, error: ares_core::SliceError) -> CliFailure {
    let ares_core::SliceError::NonFiniteFeedrate {
        #[cfg(target_os = "linux")]
        plate_index,
        #[cfg(target_os = "linux")]
        layer_height,
        #[cfg(target_os = "linux")]
        wall_loops,
        #[cfg(target_os = "linux")]
        sparse_infill_density,
        ..
    } = error
    else {
        unreachable!("slice error mapping selected the feedrate failure");
    };
    for_output(output)(
        -100,
        #[cfg(target_os = "linux")]
        plate_index,
        #[cfg(target_os = "linux")]
        layer_height,
        #[cfg(target_os = "linux")]
        wall_loops,
        #[cfg(target_os = "linux")]
        sparse_infill_density,
        #[cfg(target_os = "linux")]
        "non-finite feedrate cannot be emitted",
        format!("{error}\n"),
    )
}

// OrcaSlicer.cpp:7274–7279 uses the joined object errors in both outputs.
pub(super) fn empty_first_layers(_output: &Path, error: ares_core::SliceError) -> CliFailure {
    let message = error.to_string();
    #[cfg(target_os = "linux")]
    let ares_core::SliceError::EmptyFirstLayers {
        plate_index,
        layer_height,
        wall_loops,
        sparse_infill_density,
        ..
    } = error
    else {
        unreachable!("slice error mapping selected empty first layers");
    };
    make(
        -100,
        #[cfg(target_os = "linux")]
        (
            _output,
            plate_index,
            layer_height,
            wall_loops,
            sparse_infill_density,
            &message,
        ),
        format!("{message}\n"),
    )
}

fn make(
    return_code: i32,
    #[cfg(target_os = "linux")]
    (output, plate_index, layer_height, wall_loops, sparse, error_string): (
        &Path,
        u32,
        f64,
        i32,
        f64,
        &str,
    ),
    stderr: String,
) -> CliFailure {
    CliFailure::Family(Box::new(FamilyFailure {
        return_code,
        #[cfg(target_os = "linux")]
        plate_index,
        #[cfg(target_os = "linux")]
        layer_height,
        #[cfg(target_os = "linux")]
        wall_loops,
        #[cfg(target_os = "linux")]
        sparse_infill_density: sparse,
        #[cfg(target_os = "linux")]
        error_string: error_string.to_owned(),
        upward_machines: Vec::new(),
        downward_machines: Vec::new(),
        #[cfg(target_os = "linux")]
        warnings: Vec::new(),
        #[cfg(target_os = "linux")]
        plate_warning: None,
        #[cfg(target_os = "linux")]
        completed: Vec::new(),
        stderr,
        #[cfg(target_os = "linux")]
        output: output.to_owned(),
    }))
}
