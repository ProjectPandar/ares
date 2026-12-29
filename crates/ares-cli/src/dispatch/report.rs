use std::path::{Path, PathBuf};

use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, slicedata::SliceOutcome},
    first_3mf::Admission,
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
        &report_path(args),
        (0, "Success."),
        (0, args.strict_enabled()),
        (upward, downward),
        &warnings.take(),
    );
}

pub(super) fn report_path(args: &DirectSliceArgs) -> PathBuf {
    args.outputdir
        .as_deref()
        .unwrap_or(Path::new("."))
        .join("result.json")
}

pub(super) fn invalid(args: &DirectSliceArgs, detail: String) -> CliFailure {
    let report = report_path(args);
    #[cfg(not(target_os = "linux"))]
    let _ = &report;
    CliFailure::invalid_parameters(
        #[cfg(target_os = "linux")]
        &report,
        detail,
    )
}

pub(super) fn conflict_failure(
    args: &mut DirectSliceArgs,
    admission: &Admission,
    outcome: Option<&SliceOutcome>,
    warnings: &mut PositionalWarnings,
) -> CliFailure {
    if let Some(outcome) = outcome {
        CliFailure::slicedata_conflict_after_slice(
            #[cfg(target_os = "linux")]
            &report_path(args),
            outcome,
        )
    } else {
        let report = report_path(args);
        let (upward, downward) = if is_saved_3mf(args) {
            super::preflight::saved_conflict_reports(args, admission, &report, warnings)
        } else {
            (Vec::new(), Vec::new())
        };
        invalid(args, String::new())
            .with_upward_report(upward)
            .with_downward_report(downward)
    }
}

pub(super) fn is_saved_3mf(args: &DirectSliceArgs) -> bool {
    args.inputs.first().is_some_and(|input| {
        input
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
    })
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
