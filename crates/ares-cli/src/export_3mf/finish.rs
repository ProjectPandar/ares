use std::path::Path;

use crate::{CliFailure, args::DirectSliceArgs, progress_pipe::ProgressPipe};

use super::{archive, errors};

pub(super) type Flags = (bool, bool, bool, bool, bool, bool, bool, bool);

pub(super) type MapErrorContext<'a> =
    (&'a Path, &'a Path, bool, bool, bool, bool, bool, bool, bool);

pub(super) type FinishState<'a> = (
    &'a mut Vec<(u32, ares_core::SlicedPlate)>,
    ares_core::SlicedPlate,
    (&'a [String], &'a [String]),
);

pub(super) fn map_error(
    err: ares_core::SliceError,
    args: &mut DirectSliceArgs,
    (
        output,
        version_report,
        sliced,
        stl,
        stl_selected,
        saved_zero,
        plain_sliced,
        multi_sliced,
        unsliced_export,
    ): MapErrorContext<'_>,
    downward_failure: &mut Option<CliFailure>,
    (upward_report, downward_report): (&mut Vec<String>, &mut Vec<String>),
) -> CliFailure {
    if matches!(err, ares_core::SliceError::CliValidationComplete)
        && let Some(failure) = downward_failure.take()
    {
        return failure
            .with_upward_report(std::mem::take(upward_report))
            .with_downward_report(std::mem::take(downward_report));
    }
    errors::map_export_error(
        err,
        errors::ExportErrorContext {
            args,
            output,
            version_report,
            sliced,
            stl,
            stl_selected,
            saved_zero,
            plain_sliced,
            multi_sliced,
            unsliced_export,
            upward_report: std::mem::take(upward_report),
            downward_report: std::mem::take(downward_report),
        },
    )
}

pub(super) fn publish_and_finish(
    args: &mut DirectSliceArgs,
    pipe: &ProgressPipe,
    (output, version_report, archive_bytes, warnings): (
        &Path,
        &Path,
        &[u8],
        &mut crate::PositionalWarnings,
    ),
    (
        sliced,
        stl,
        stl_selected,
        arranged_stl,
        plain_input,
        unsliced_export,
        stl_unsliced,
        multi_sliced,
    ): Flags,
    (completed, sliced_plate, (upward_report, downward_report)): FinishState<'_>,
) -> Result<(), CliFailure> {
    pipe.export_milestones();
    #[cfg(target_os = "linux")]
    let unsliced_export = {
        let mut unsliced_export = unsliced_export;
        if multi_sliced && completed.is_empty() {
            unsliced_export = true;
        }
        unsliced_export
    };
    #[cfg(not(target_os = "linux"))]
    let _ = (warnings, unsliced_export, stl_unsliced, multi_sliced);
    if !archive::publish(output, archive_bytes, &mut args.diagnostics) {
        if sliced && !stl_selected && (plain_input || (stl && !arranged_stl)) {
            completed.push((1, sliced_plate));
        }
        return Err(
            archive::failure(output, version_report, std::mem::take(completed))
                .with_upward_report(upward_report.to_vec())
                .with_downward_report(downward_report.to_vec()),
        );
    }
    #[cfg(target_os = "linux")]
    super::model::finish_success(
        args,
        version_report,
        warnings,
        (
            stl,
            stl_unsliced,
            arranged_stl,
            plain_input,
            unsliced_export,
        ),
        super::options::ExportSuccessReports {
            upward: upward_report,
            downward: downward_report,
            sliced_plate,
            completed,
        },
    );
    Ok(())
}
