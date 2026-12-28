//! `OrcaSlicer.cpp:7100–7286`: every action slices and exports its plates here.
use std::{fs, io::Write, path::Path};

use ares_core::{SliceError, SlicedPlate};

use super::{CliFailure, slicing};
use crate::diagnostics::DiagnosticLog;

/// Whether `validate()`, `process()`, or `export_gcode()` raised a per-plate error.
pub(crate) fn is_plate_error(error: &SliceError) -> bool {
    matches!(
        error,
        SliceError::Validate { .. }
            | SliceError::FilamentsDifferentTemperature { .. }
            | SliceError::SequentialPrintCollision { .. }
            | SliceError::LayeredPrintCollision { .. }
            | SliceError::GcodePathConflict(_)
            | SliceError::SlicingWarningsRejected
            | SliceError::EmptyFirstLayers { .. }
            | SliceError::Slicing { .. }
            | SliceError::WipeTowerOutsidePrintableArea { .. }
            | SliceError::FilamentHeadGrouping { .. }
            | SliceError::CustomGCode { .. }
            | SliceError::ToolpathOutsidePrintableArea { .. }
    )
}

/// Publishes what the failed plate leaves in `directory` and reports the failure.
pub(crate) fn plate_failure(
    mut error: SliceError,
    output: &Path,
    (plate, mut report, completed): (u32, SlicedPlate, Vec<(u32, SlicedPlate)>),
    (diagnostics, directory, filename): (
        &mut DiagnosticLog,
        Option<&Path>,
        Option<&Result<String, String>>,
    ),
    (no_check, strict): (bool, bool),
) -> CliFailure {
    let refused = if matches!(error, SliceError::SlicingWarningsRejected) {
        slicing::check_direct(
            (diagnostics, no_check, strict),
            #[cfg(target_os = "linux")]
            output,
            (plate, &report),
            &[],
        )
        .err()
    } else {
        slicing::path_conflict(
            &error,
            diagnostics,
            #[cfg(target_os = "linux")]
            output,
            plate,
            #[cfg(target_os = "linux")]
            &report,
        )
    };
    // OrcaSlicer.cpp:7114,7134–7156: these exits come before the plate's warnings are
    // recorded, or `check_direct` already attached the recorded ones.
    if refused.is_some()
        || matches!(
            error,
            SliceError::EmptyFirstLayers { .. } | SliceError::WipeTowerOutsidePrintableArea { .. }
        )
    {
        report.warnings.clear();
    }
    let failure = refused.unwrap_or_else(|| {
        let directory = directory.filter(|directory| !directory.as_os_str().is_empty());
        if let Some(directory) = directory {
            let path = directory.join(format!("plate_{plate}.gcode"));
            let filename = filename.filter(|_| path.is_dir());
            if let Some(write_error) = stage_retained_gcode(&error, filename, &path, diagnostics) {
                error = write_error;
            }
        }
        diagnostics.prepare_slicing_output_parent(directory, &mut error);
        diagnostics.project_slice_error(directory, plate, &error);
        #[cfg(target_os = "linux")]
        let detail = slicing::raw_validation_detail(&error, no_check);
        let failure = super::slice_error_to_failure_staged(
            error,
            output,
            #[cfg(target_os = "linux")]
            plate,
        );
        #[cfg(target_os = "linux")]
        let failure = failure.with_validation_detail(detail);
        failure
    });
    #[cfg(target_os = "linux")]
    let failure = failure.with_plate_batch(plate, report, completed);
    #[cfg(not(target_os = "linux"))]
    let _ = completed;
    failure
}

/// `GCode.cpp:2901–2967`: the files a failed export leaves at the plate path.
pub(crate) fn stage_retained_gcode(
    error: &SliceError,
    filename: Option<&Result<String, String>>,
    output: &Path,
    diagnostics: &mut DiagnosticLog,
) -> Option<SliceError> {
    let (result, plate_index, layer_height, wall_loops, sparse_infill_density) = match error {
        SliceError::ToolpathOutsidePrintableArea {
            gcode,
            plate_index,
            layer_height,
            wall_loops,
            sparse_infill_density,
            ..
        } => (
            crate::gcode_file_sink::write_gcode(filename, output, gcode, diagnostics),
            plate_index,
            layer_height,
            wall_loops,
            sparse_infill_density,
        ),
        SliceError::CustomGCode {
            staged,
            plate_index,
            layer_height,
            wall_loops,
            sparse_infill_density,
            ..
        } => {
            let mut path = output.to_owned();
            let result = crate::gcode_file_sink::open_plate(&mut path, filename, diagnostics)
                .and_then(|(mut file, tmp)| match staged {
                    Some(gcode) => file.write_all(gcode),
                    None => fs::remove_file(tmp),
                });
            (
                result,
                plate_index,
                layer_height,
                wall_loops,
                sparse_infill_density,
            )
        }
        _ => return None,
    };
    result.err().map(|error| SliceError::Slicing {
        message: error.to_string(),
        plate_index: *plate_index,
        layer_height: *layer_height,
        wall_loops: *wall_loops,
        sparse_infill_density: *sparse_infill_density,
        export_started: true,
    })
}
