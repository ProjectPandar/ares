use std::path::Path;

use crate::{CliFailure, args::DirectSliceArgs, progress_pipe::ProgressPipe};

use super::{archive, model, options};

pub(super) type Flags = (bool, bool, bool, bool, bool, bool, bool);

pub(super) fn publish_and_finish(
    args: &mut DirectSliceArgs,
    pipe: &ProgressPipe,
    (output, version_report, archive_bytes, warnings): (
        &Path,
        &Path,
        &[u8],
        &mut crate::PositionalWarnings,
    ),
    (sliced, stl, stl_selected, arranged_stl, plain_input, unsliced_export, stl_unsliced): Flags,
    (completed, sliced_plate, (upward_report, downward_report)): (
        &mut Vec<(u32, ares_core::SlicedPlate)>,
        ares_core::SlicedPlate,
        (&[String], &[String]),
    ),
) -> Result<(), CliFailure> {
    pipe.export_milestones();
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
    model::finish_success(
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
        options::ExportSuccessReports {
            upward: upward_report,
            downward: downward_report,
            sliced_plate,
            completed,
        },
    );
    Ok(())
}
