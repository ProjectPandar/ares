use std::path::{Path, PathBuf};

use ares_core::{CliSavedSlicedProject, SliceError};

use crate::{CliFailure, args::DirectSliceArgs, failure::slice_error_to_failure};

pub(super) fn reject_later_project(
    args: &DirectSliceArgs,
    arranged_stl: bool,
    report: &Path,
) -> Result<(), CliFailure> {
    if args.inputs.len() <= 1 || arranged_stl {
        return Ok(());
    }
    for path in args.inputs.iter().skip(1) {
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
            && let Ok(bytes) = std::fs::read(path)
            && ares_core::is_bbl_family_3mf_input(&bytes)
        {
            return Err(CliFailure::invalid_file_list_order(report));
        }
    }
    Ok(())
}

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
