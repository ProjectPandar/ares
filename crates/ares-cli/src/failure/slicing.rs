//! `OrcaSlicer.cpp:7141–7172`: gate export on typed slicing warnings.
#[cfg(target_os = "linux")]
use std::path::Path;

use super::{CliFailure, FamilyFailure};
use ares_core::{PrintWarning, SliceError, SlicedPlate, SlicingNotificationType, WarningLevel};

impl CliFailure {
    pub(crate) fn with_stl_reports(
        self,
        (_plate, _settings): (u32, Option<(f64, i32, f64)>),
        _completed: Vec<(u32, SlicedPlate)>,
    ) -> Self {
        #[cfg(target_os = "linux")]
        {
            let Self::Family(mut family) = self else {
                return self;
            };
            // `CLI_CONFIG_FILE_ERROR` (`OrcaSlicer.cpp:2205–2260`) and
            // `CLI_INVALID_PRINTER_TECH` (`:4254-4262`) are global, so an
            // arranged STL batch must not attach plate metadata to them.
            if matches!(family.return_code, -5 | -7) {
                return Self::Family(family);
            }
            if _plate != 0 {
                family.plate_index = _plate;
            }
            if let Some(settings) = _settings {
                (
                    family.layer_height,
                    family.wall_loops,
                    family.sparse_infill_density,
                ) = settings;
            }
            let warnings = std::mem::take(&mut family.warnings);
            for (id, report) in _completed {
                family
                    .completed
                    .push(crate::result_json::SlicedPlateEntry::from_plate(
                        id, &report,
                    ));
                family
                    .warnings
                    .extend(crate::result_json::slicing_warnings(id, report.warnings));
            }
            family.warnings.extend(warnings);
            Self::Family(family)
        }
        #[cfg(not(target_os = "linux"))]
        self
    }
}

pub(super) fn empty_volume_after_unrotated_arrange(
    output: &std::path::Path,
    plate: u32,
) -> CliFailure {
    // OrcaSlicer.cpp:6565–6572 writes the reason to both stderr and the result report.
    const REASON: &str = "No object is fully inside the print volume. Arrange ran without rotations. If an object only fits the bed when rotated, pass --allow-rotations. Otherwise the plate is empty or an object is larger than the printable area or height.";
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    CliFailure::admission_error(
        #[cfg(target_os = "linux")]
        output,
        format!("plate {plate}: {REASON}\n"),
        -50,
        #[cfg(target_os = "linux")]
        plate,
        REASON,
    )
}

fn is_empty_layer_warning(warning: &PrintWarning) -> bool {
    warning.level == WarningLevel::Critical
        && warning.message_type == SlicingNotificationType::EmptyGcodeLayers
}

pub(crate) fn check(
    args: &crate::SliceArgs,
    plate: &ares_core::SlicedPlate,
    upward: &[String],
) -> Result<(), CliFailure> {
    let id = args.plate.unwrap_or(1);
    let Some((failure, _)) = critical_failure(
        #[cfg(target_os = "linux")]
        args.output(),
        id,
        plate,
    ) else {
        return Ok(());
    };
    let failure = failure.with_upward_report(upward.to_vec());
    #[cfg(target_os = "linux")]
    let failure = failure.with_slicing_warnings(id, plate.warnings.clone());
    Err(failure)
}

pub(crate) fn critical_failure(
    #[cfg(target_os = "linux")] output: &Path,
    id: u32,
    plate: &ares_core::SlicedPlate,
) -> Option<(CliFailure, usize)> {
    let (index, warning) = plate
        .warnings
        .iter()
        .enumerate()
        .find(|(_, warning)| is_empty_layer_warning(warning))?;
    let failure = warning_failure(
        #[cfg(target_os = "linux")]
        output,
        id,
        #[cfg(target_os = "linux")]
        plate,
        (warning, true),
    );
    Some((failure, index))
}

pub(crate) fn check_direct(
    (diagnostics, no_check, strict): (&mut crate::diagnostics::DiagnosticLog, bool, bool),
    #[cfg(target_os = "linux")] output: &Path,
    (plate_index, plate): (u32, &SlicedPlate),
    upward: &[String],
) -> Result<(), CliFailure> {
    let Some(rejected) = log_warnings((diagnostics, no_check, strict), (plate_index, plate)) else {
        return Ok(());
    };
    let failure = warning_failure(
        #[cfg(target_os = "linux")]
        output,
        plate_index,
        #[cfg(target_os = "linux")]
        plate,
        (&plate.warnings[rejected], false),
    )
    .with_upward_report(upward.to_vec());
    #[cfg(target_os = "linux")]
    let failure = failure.with_slicing_warnings(plate_index, plate.warnings[..=rejected].to_vec());
    Err(failure)
}

/// Logs the plate's warnings up to the first one that rejects the export, and returns its index.
pub(crate) fn log_warnings(
    (diagnostics, no_check, strict): (&mut crate::diagnostics::DiagnosticLog, bool, bool),
    (plate_index, plate): (u32, &SlicedPlate),
) -> Option<usize> {
    plate.warnings.iter().position(|warning| {
        match warning.level {
            WarningLevel::NonCritical => diagnostics.warning(format_args!(
                "plate {plate_index}: found NON_CRITICAL slicing warnings: {}",
                warning.message,
            )),
            WarningLevel::Critical => diagnostics.warning(format_args!(
                "plate {plate_index}: found slicing warnings: {}, no_check={}",
                warning.message,
                u8::from(no_check),
            )),
        }
        warning.rejects_cli_export(no_check, strict)
    })
}

pub(crate) fn selected_failure(
    mut error: SliceError,
    output: &std::path::Path,
    (plate, _report): (u32, &SlicedPlate),
    (diagnostics, directory, _no_check): (
        &mut crate::diagnostics::DiagnosticLog,
        Option<&std::path::Path>,
        bool,
    ),
    (filename, saved): (Option<&Result<String, String>>, bool),
) -> CliFailure {
    if directory.is_some_and(|directory| !directory.as_os_str().is_empty())
        && let Some(write_error) =
            super::plate::stage_retained_gcode(&error, filename, output, diagnostics)
    {
        error = write_error;
    }
    diagnostics.prepare_slicing_output_parent(directory, &mut error);
    diagnostics.project_slice_error(directory, plate, &error);
    if let Some(failure) = path_conflict(
        &error,
        diagnostics,
        #[cfg(target_os = "linux")]
        output,
        plate,
        #[cfg(target_os = "linux")]
        _report,
    ) {
        return failure;
    }
    #[cfg(target_os = "linux")]
    let keep_warnings = !matches!(
        &error,
        SliceError::EmptyFirstLayers { .. } | SliceError::WipeTowerOutsidePrintableArea { .. }
    ) && !_report.warnings.is_empty();
    #[cfg(target_os = "linux")]
    let detail = raw_validation_detail(&error, _no_check);
    #[cfg(target_os = "linux")]
    let keep_plate_metadata = !matches!(
        &error,
        SliceError::GroundFacePointMiss
            | SliceError::InvalidScaleRatio(_)
            | SliceError::InvalidRotationAngle(_)
            | SliceError::ColoredObjMissingFilaments
            | SliceError::ColoredObjFilamentColourOverride
            | SliceError::MissingProjectPlate(_)
            | SliceError::InvalidPlateSelection { .. }
            | SliceError::RepetitionsOfAllPlates
            | SliceError::RepetitionsPlateOutOfRange { .. }
            | SliceError::MixedFilamentInvalid { plate_index: 0, .. }
    );
    let failure = CliFailure::selected_project_error(error, output, (plate, saved));
    #[cfg(target_os = "linux")]
    let failure = failure.with_validation_detail(detail);
    #[cfg(target_os = "linux")]
    let failure = if keep_plate_metadata {
        failure.with_plate_metadata(plate, _report)
    } else {
        failure
    };
    #[cfg(target_os = "linux")]
    let failure = if keep_warnings {
        failure.with_slicing_warnings(plate, _report.warnings.clone())
    } else {
        failure
    };
    failure
}

#[cfg(target_os = "linux")]
pub(crate) fn raw_validation_detail(error: &SliceError, no_check: bool) -> Option<String> {
    if !no_check {
        return None;
    }
    match error {
        SliceError::Validate { message, .. }
        | SliceError::FilamentsDifferentTemperature { message, .. }
        | SliceError::SequentialPrintCollision { message, .. }
        | SliceError::LayeredPrintCollision { message, .. } => Some(message.clone()),
        _ => None,
    }
}

pub(crate) fn path_conflict(
    error: &SliceError,
    diagnostics: &mut crate::diagnostics::DiagnosticLog,
    #[cfg(target_os = "linux")] output: &std::path::Path,
    plate_index: u32,
    #[cfg(target_os = "linux")] plate: &SlicedPlate,
) -> Option<CliFailure> {
    let SliceError::GcodePathConflict([first, second]) = error else {
        return None;
    };
    // Print.cpp:3963 and OrcaSlicer.cpp:7136 write to the error log, not stderr.
    diagnostics.error(format_args!(
        "gcode path conflicts found between {first} and {second}"
    ));
    diagnostics.error(format_args!(
        "plate {plate_index}: found slicing result conflict!"
    ));
    Some(CliFailure::Family(Box::new(FamilyFailure {
        return_code: -101,
        #[cfg(target_os = "linux")]
        plate_index,
        #[cfg(target_os = "linux")]
        layer_height: plate.layer_height,
        #[cfg(target_os = "linux")]
        wall_loops: plate.wall_loops,
        #[cfg(target_os = "linux")]
        sparse_infill_density: plate.sparse_infill_density,
        #[cfg(target_os = "linux")]
        error_string: " G-code conflicts detected after slicing. Please make sure the 3mf file can be successfully sliced in the latest Orca Slicer. If the file slices normally in Orca Slicer, try moving the wipe tower further from other models, as we use more conservative parameters for it during upload.".into(),
        upward_machines: Vec::new(),
        downward_machines: Vec::new(),
        #[cfg(target_os = "linux")]
        warnings: Vec::new(),
        #[cfg(target_os = "linux")]
        plate_warning: None,
        #[cfg(target_os = "linux")]
        completed: Vec::new(),
        stderr: String::new(),
        #[cfg(target_os = "linux")]
        output: output.to_owned(),
    })))
}

fn warning_failure(
    #[cfg(target_os = "linux")] output: &Path,
    plate_index: u32,
    #[cfg(target_os = "linux")] plate: &SlicedPlate,
    (warning, emit_stderr): (&PrintWarning, bool),
) -> CliFailure {
    CliFailure::Family(Box::new(FamilyFailure {
        return_code: -100,
        #[cfg(target_os = "linux")]
        plate_index,
        #[cfg(target_os = "linux")]
        layer_height: plate.layer_height,
        #[cfg(target_os = "linux")]
        wall_loops: plate.wall_loops,
        #[cfg(target_os = "linux")]
        sparse_infill_density: plate.sparse_infill_density,
        #[cfg(target_os = "linux")]
        error_string: "Failed slicing the model. Please verify the slicing of all plates on Orca Slicer before uploading.".to_owned(),
        upward_machines: Vec::new(),
        downward_machines: Vec::new(),
        #[cfg(target_os = "linux")]
        warnings: Vec::new(),
        #[cfg(target_os = "linux")]
        plate_warning: Some(warning.message.clone()),
        #[cfg(target_os = "linux")]
        completed: Vec::new(),
        stderr: if emit_stderr {
            format!(
                "plate {plate_index}: found slicing warnings: {}\n",
                warning.message
            )
        } else {
            String::new()
        },
        #[cfg(target_os = "linux")]
        output: output.to_owned(),
    }))
}
