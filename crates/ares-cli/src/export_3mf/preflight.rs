use std::path::{Path, PathBuf};

use ares_core::{CliSavedSlicedProject, SliceError};

use crate::{CliFailure, args::DirectSliceArgs, failure::slice_error_to_failure};

pub(super) fn admit_saved_project<'a>(
    input: &'a [u8],
    allow_newer_file: bool,
    normative_check: bool,
    report: &Path,
) -> Result<Result<CliSavedSlicedProject<'a>, SliceError>, CliFailure> {
    match CliSavedSlicedProject::admit(input, allow_newer_file, normative_check) {
        Ok(project) => Ok(Ok(project)),
        Err(error @ SliceError::PostProcessNotSupported) => Err(slice_error_to_failure(
            error,
            report,
            #[cfg(target_os = "linux")]
            0,
        )),
        Err(error) => Ok(Err(error)),
    }
}

pub(super) fn import_error(
    error: SliceError,
    inputs: &[PathBuf],
    output: &Path,
    report: &Path,
) -> CliFailure {
    if matches!(error, SliceError::PostProcessNotSupported) {
        return slice_error_to_failure(
            error,
            report,
            #[cfg(target_os = "linux")]
            0,
        );
    }
    CliFailure::import_or_export_error(
        error,
        inputs,
        output,
        #[cfg(target_os = "linux")]
        report,
    )
}

pub(super) fn report_path(args: &DirectSliceArgs) -> std::path::PathBuf {
    args.outputdir
        .as_deref()
        .unwrap_or_else(|| Path::new("."))
        .join("result.json")
}

pub(super) fn project_failed(output: &Path, detail: String) -> CliFailure {
    CliFailure::project_export(output, false, detail)
}

pub(super) fn input_count_failed(output: &Path) -> CliFailure {
    project_failed(
        output,
        "3MF export requires exactly one input model".to_owned(),
    )
}

/// Read positional inputs in Native order: for multiple inputs, admit the
/// leading one before reading the next, then reject a later BBL project.
pub(super) fn read_models_ordered<'a>(
    inputs: &'a [PathBuf],
    (allow_newer_file, normative_check, stl, sliced, plain_input): (bool, bool, bool, bool, bool),
    (output, report): (&Path, &Path),
) -> Result<Vec<(Vec<u8>, &'a str)>, CliFailure> {
    let mut models = Vec::with_capacity(inputs.len());
    for (index, path) in inputs.iter().enumerate() {
        let (bytes, filename) = super::model::read_model(path, output)?;
        if inputs.len() > 1 {
            let is_3mf = Path::new(filename)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"));
            if index == 0 && !stl {
                if is_3mf && !sliced {
                    crate::check_positional_project_version(&bytes, allow_newer_file, report)?;
                }
                crate::project_checks::admit_leading_input(
                    &bytes,
                    filename,
                    path,
                    (allow_newer_file, normative_check, sliced && !plain_input),
                    (output, report, inputs),
                )?;
            } else if index > 0 && is_3mf && ares_core::is_bbl_family_3mf_input(&bytes) {
                return Err(CliFailure::invalid_file_list_order(report));
            }
        }
        models.push((bytes, filename));
    }
    Ok(models)
}

/// Write the success result document for the export route.
#[cfg(target_os = "linux")]
pub(super) fn write_success_report(
    args: &DirectSliceArgs,
    version_report: &Path,
    warnings: &mut crate::PositionalWarnings,
    (stl, stl_unsliced, arranged_stl, plain_input): (bool, bool, bool, bool),
    (upward_report, sliced_plate, completed): (
        &[String],
        ares_core::SlicedPlate,
        &[(u32, ares_core::SlicedPlate)],
    ),
) {
    if (stl && !arranged_stl) || plain_input {
        if let Some(selection) = args.selection {
            crate::result_json::Success {
                strict_mode: args.strict_enabled(),
                output: &version_report,
                plate: 1,
                plate_index: selection as u32,
                sliced_plate,
                upward_machines: &upward_report,
                downward_machines: &[],
            }
            .write_with_plate(!stl_unsliced, warnings.take());
        } else {
            crate::result_json::write_action_result(
                &version_report,
                (0, "Success."),
                (0, args.strict_enabled()),
                &upward_report,
                &warnings.take(),
            );
        }
    } else if let Some(selection) = args.selection {
        crate::result_json::write_plate_batch(
            &version_report,
            (selection as u32, args.strict_enabled()),
            warnings.take(),
            (&upward_report, &[]),
            &completed,
        );
    } else {
        crate::result_json::write_action_result(
            &version_report,
            (0, "Success."),
            (0, args.strict_enabled()),
            &upward_report,
            &warnings.take(),
        );
    }
}
