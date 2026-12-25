use std::path::Path;

use ares_core::{CliPlateFailure, CliPlateFailureKind, SliceError, SlicedPlate};

use crate::{CliFailure, diagnostics::DiagnosticLog, failure::slicing};

/// Reports the plate that stopped the export after the plates before it were completed
/// (`OrcaSlicer.cpp:7134-7193,7280-7285`).
pub(super) fn failure(
    failure: CliPlateFailure,
    rejected: Option<CliFailure>,
    (diagnostics, no_check, strict): (&mut DiagnosticLog, bool, bool),
    output: &Path,
    (upward, downward, _completed): (Vec<String>, Vec<String>, Vec<(u32, SlicedPlate)>),
) -> CliFailure {
    let CliPlateFailure {
        kind,
        plate,
        mut report,
    } = failure;
    let CliPlateFailureKind::Slice(error) = kind else {
        return CliFailure::invalid_slice_selection(
            #[cfg(target_os = "linux")]
            output,
        );
    };
    let rejected = rejected
        .or_else(|| {
            matches!(*error, SliceError::SlicingWarningsRejected)
                .then(|| {
                    slicing::check_direct(
                        (diagnostics, no_check, strict),
                        #[cfg(target_os = "linux")]
                        output,
                        (plate, &report),
                        &[],
                    )
                })?
                .err()
        })
        .or_else(|| {
            slicing::path_conflict(
                &error,
                diagnostics,
                #[cfg(target_os = "linux")]
                output,
                plate,
                #[cfg(target_os = "linux")]
                &report,
            )
        });
    let failure = match rejected {
        Some(failure) => {
            // The admission already attached the warnings it read.
            report.warnings.clear();
            failure
        }
        None => {
            diagnostics.project_slice_error(None, plate, &error);
            let triangles = matches!(*error, SliceError::TriangleCountExceedsLimit { .. });
            let failure = if triangles {
                slicing::all_plates_failure(
                    *error,
                    output,
                    #[cfg(target_os = "linux")]
                    plate,
                    no_check,
                )
            } else {
                crate::failure::slice_error_to_failure(
                    *error,
                    output,
                    #[cfg(target_os = "linux")]
                    plate,
                )
            };
            #[cfg(target_os = "linux")]
            let failure = if triangles {
                failure
            } else {
                failure.with_plate_metadata(plate, &report)
            };
            failure
        }
    }
    .with_upward_report(upward)
    .with_downward_report(downward);
    #[cfg(target_os = "linux")]
    let failure = failure.with_plate_batch(plate, *report, _completed);
    failure
}

pub(super) struct SinglePlatePaths<'a> {
    pub(super) version_report: &'a Path,
    pub(super) loose: Option<&'a Path>,
    pub(super) outputdir: Option<&'a Path>,
    pub(super) output_name: Option<&'a Result<String, String>>,
}

/// Maps a single-plate saved sliced export error onto the CLI failure channel
/// (`OrcaSlicer.cpp:7134-7193`).
pub(super) fn single_plate_error(
    error: SliceError,
    plate: SlicedPlate,
    (diagnostics, no_check): (&mut DiagnosticLog, bool),
    paths: SinglePlatePaths<'_>,
    (upward, downward): (&mut Vec<String>, &mut Vec<String>),
) -> Result<SliceError, CliFailure> {
    let SinglePlatePaths {
        version_report,
        loose,
        outputdir,
        output_name,
    } = paths;
    if !matches!(
        error,
        SliceError::GcodePathConflict(_)
            | SliceError::NoSuitableObjects(_)
            | SliceError::EmptySelectedPlate
            | SliceError::EmptyVolumeBeforeApply
            | SliceError::PartlyOutside(_)
            | SliceError::NozzleManualAdmission
            | SliceError::Validate { .. }
            | SliceError::FilamentsDifferentTemperature { .. }
            | SliceError::SequentialPrintCollision { .. }
            | SliceError::LayeredPrintCollision { .. }
            | SliceError::EmptyFirstLayers { .. }
            | SliceError::Slicing { .. }
            | SliceError::WipeTowerOutsidePrintableArea { .. }
            | SliceError::FilamentHeadGrouping { .. }
            | SliceError::MixedFilamentInvalid { .. }
            | SliceError::CustomGCode { .. }
            | SliceError::TriangleCountExceedsLimit { .. }
            | SliceError::ToolpathOutsidePrintableArea { .. }
    ) {
        return Ok(error);
    }
    #[cfg(target_os = "linux")]
    let custom = matches!(error, SliceError::CustomGCode { .. });
    let (failure_output, failure_directory) =
        if matches!(error, SliceError::ToolpathOutsidePrintableArea { .. }) {
            (loose.unwrap_or(version_report), outputdir)
        } else {
            (version_report, None)
        };
    let failure = slicing::selected_failure(
        error,
        failure_output,
        (1, &plate),
        (diagnostics, failure_directory, no_check),
        (output_name, true),
    )
    .with_upward_report(std::mem::take(upward))
    .with_downward_report(std::mem::take(downward));
    // Only a template exception occurs after the warning pass here (OrcaSlicer.cpp:7178–7193).
    #[cfg(target_os = "linux")]
    let failure = if custom {
        failure.with_slicing_warnings(1, plate.warnings)
    } else {
        failure
    };
    Err(failure)
}
