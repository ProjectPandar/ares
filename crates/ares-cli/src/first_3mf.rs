use std::path::{Path, PathBuf};

use ares_core::{CliPresetProject, SlicerContext};

use crate::failure::{CliFailure, mixed_filament_load_failure, slice_error_to_failure};

/// One shared CLI admission for the first positional saved 3MF: version and
/// normative post_process are checked before the `inherits_group` warning,
/// and the mixed-slot gate runs before any transform, action or plate pick.
pub(super) fn admit_direct(args: &crate::args::DirectSliceArgs) -> Result<(), CliFailure> {
    let report = args
        .outputdir
        .as_deref()
        .unwrap_or_else(|| Path::new("."))
        .join("result.json");
    admit(
        &args.inputs,
        args.allow_newer_file,
        args.project_actions.normative_check,
        &report,
    )
}

pub(super) fn admit_slice(args: &crate::SliceArgs) -> Result<(), CliFailure> {
    admit(
        &args.inputs,
        args.allow_newer_file,
        args.project_actions.normative_check,
        args.output(),
    )
}

pub(super) fn admit(
    inputs: &[PathBuf],
    allow_newer_file: bool,
    normative_check: bool,
    report: &Path,
) -> Result<(), CliFailure> {
    let Some(first) = inputs.first() else {
        return Ok(());
    };
    if !first
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
    {
        return Ok(());
    }
    let Ok(bytes) = std::fs::read(first) else {
        return Ok(());
    };
    let Ok(project) = CliPresetProject::open_3mf(&bytes, allow_newer_file) else {
        return Ok(());
    };
    let context = SlicerContext::new(0).with_normative_check(normative_check);
    if let Err(error) = project.check_post_process(&context) {
        return Err(slice_error_to_failure(
            error,
            report,
            #[cfg(target_os = "linux")]
            0,
        ));
    }
    crate::positional_warnings::report_mixed_load_warning(project.mixed_load_warning());
    if let Err(error) = project.check_mixed_filament_load() {
        let upward = match project.upward_source() {
            Ok(source) => crate::compatible_machine::export_upward(source, None)?,
            Err(error) => {
                return Err(slice_error_to_failure(
                    error,
                    report,
                    #[cfg(target_os = "linux")]
                    0,
                ));
            }
        };
        return Err(mixed_filament_load_failure(error, report, upward));
    }
    Ok(())
}
