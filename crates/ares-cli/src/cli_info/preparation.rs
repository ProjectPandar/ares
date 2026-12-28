use std::path::Path;

use ares_core::CliModel;

use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, slice_error_to_failure},
};

pub(super) fn scope_model(
    models: &mut [CliModel],
    args: &DirectSliceArgs,
    report: &Path,
    upward_report: &[String],
) -> Result<(), CliFailure> {
    let Some(selection) = args.selection else {
        return Ok(());
    };
    let saved_first = matches!(models.first(), Some(CliModel::Saved(_)));
    let Some(CliModel::Saved(project) | CliModel::Plain(project, _)) = models.first_mut() else {
        return Ok(());
    };
    project
        .prepare_cli_plate_scope(selection)
        .map_err(|error| {
            slice_error_to_failure(
                error,
                report,
                #[cfg(target_os = "linux")]
                0,
            )
            .with_upward_report(upward_report.to_vec())
        })?;
    if saved_first
        && args.plate_to_slice > 0
        && let Some(repetitions) = args.repetitions
    {
        project.duplicate_cli_selected_plate(
            args.plate_to_slice as u32,
            repetitions,
            &args.skip_objects,
        );
    }
    Ok(())
}
