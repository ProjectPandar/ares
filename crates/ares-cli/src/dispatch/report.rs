use crate::{
    args::DirectSliceArgs, failure::slicedata::SliceOutcome,
    positional_warnings::PositionalWarnings,
};

pub(super) fn write_success(
    args: &DirectSliceArgs,
    upward: &[String],
    downward: &[String],
    warnings: &mut PositionalWarnings,
) {
    #[cfg(not(target_os = "linux"))]
    let _ = (args, upward, downward, warnings);
    #[cfg(target_os = "linux")]
    crate::result_json::write_action_result_with_downward(
        &super::failure::report_path(args),
        (0, "Success."),
        (0, args.strict_enabled()),
        (upward, downward),
        &warnings.take(),
    );
}

#[cfg(target_os = "linux")]
pub(super) fn write_deferred_slice_success(
    args: &DirectSliceArgs,
    outcome: Option<&SliceOutcome>,
    warnings: &mut PositionalWarnings,
) {
    let report = super::failure::report_path(args);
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
    let warnings = outcome.map_or_else(|| warnings.take(), |outcome| outcome.warnings.clone());
    crate::result_json::write_action_result(
        &report,
        (0, "Success."),
        (plate_index, args.strict_enabled()),
        outcome.map_or(&[], |outcome| &outcome.upward_machines),
        &warnings,
    );
}

#[cfg(not(target_os = "linux"))]
pub(super) fn write_deferred_slice_success(
    _args: &DirectSliceArgs,
    _outcome: Option<&SliceOutcome>,
    _warnings: &mut PositionalWarnings,
) {
}
