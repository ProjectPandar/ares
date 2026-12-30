use std::path::{Path, PathBuf};

use super::{DirectSliceArgs, preflight};
use crate::{
    failure::{CliFailure, slicedata::SliceOutcome},
    first_3mf::Admission,
    positional_warnings::PositionalWarnings,
};

pub(crate) fn report_path(args: &DirectSliceArgs) -> PathBuf {
    args.outputdir
        .as_deref()
        .unwrap_or(Path::new("."))
        .join("result.json")
}

pub(crate) fn invalid(args: &DirectSliceArgs, detail: String) -> CliFailure {
    let report = report_path(args);
    #[cfg(not(target_os = "linux"))]
    let _ = &report;
    CliFailure::invalid_parameters(
        #[cfg(target_os = "linux")]
        &report,
        detail,
    )
}

pub(crate) fn conflict_failure(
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
            preflight::saved_conflict_reports(args, admission, &report, warnings)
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
