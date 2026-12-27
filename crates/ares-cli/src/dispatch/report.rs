use std::path::{Path, PathBuf};

use crate::{
    args::DirectSliceArgs, failure::slicedata::SliceOutcome,
    positional_warnings::PositionalWarnings,
};

pub(super) fn report_path(args: &DirectSliceArgs) -> PathBuf {
    args.outputdir
        .as_deref()
        .unwrap_or(Path::new("."))
        .join("result.json")
}

pub(super) fn write_success(
    args: &DirectSliceArgs,
    upward: &[String],
    warnings: &mut PositionalWarnings,
) {
    #[cfg(not(target_os = "linux"))]
    let _ = (args, upward, warnings);
    #[cfg(target_os = "linux")]
    crate::result_json::write_action_result(
        &report_path(args),
        (0, "Success."),
        (0, args.strict_enabled()),
        upward,
        &warnings.take(),
    );
}

#[cfg(target_os = "linux")]
pub(super) fn write_deferred_slice_success(
    args: &DirectSliceArgs,
    outcome: Option<&SliceOutcome>,
    warnings: &mut PositionalWarnings,
) {
    let report = report_path(args);
    let plate_index = args.selection.unwrap_or_default().max(0) as u32;
    if let Some(outcome) = outcome
        && !outcome.completed.is_empty()
    {
        crate::result_json::write_plate_batch(
            &report,
            (plate_index, args.strict_enabled()),
            warnings.take(),
            (&outcome.upward_machines, &outcome.downward_machines),
            &outcome.completed,
        );
        return;
    }
    let _ = report;
    crate::result_json::write_action_result(
        &report,
        (0, "Success."),
        (plate_index, args.strict_enabled()),
        &[],
        &warnings.take(),
    );
}

#[cfg(not(target_os = "linux"))]
pub(super) fn write_deferred_slice_success(
    _args: &DirectSliceArgs,
    _outcome: Option<&SliceOutcome>,
    _warnings: &mut PositionalWarnings,
) {
}

pub(super) fn is_saved_3mf(args: &DirectSliceArgs) -> bool {
    args.inputs
        .first()
        .is_some_and(|input| crate::input_extension(input).as_deref() == Some("3mf"))
}
