use std::path::{Path, PathBuf};

use crate::CliFailure;

pub(super) fn version_report(args: &crate::args::DirectSliceArgs) -> PathBuf {
    args.outputdir
        .as_deref()
        .unwrap_or_else(|| Path::new("."))
        .join("result.json")
}

#[cfg(target_os = "linux")]
pub(super) fn finish_success(
    args: &crate::args::DirectSliceArgs,
    version_report: &Path,
    warnings: &mut crate::PositionalWarnings,
    flags: (bool, bool, bool, bool, bool),
    reports: super::options::ExportSuccessReports<'_>,
) {
    super::preflight::write_success_report(args, version_report, warnings, flags, reports);
}

pub(super) fn import_error(
    error: ares_core::SliceError,
    inputs: &[PathBuf],
    output: &Path,
    version_report: &Path,
) -> CliFailure {
    #[cfg(not(target_os = "linux"))]
    let _ = version_report;
    CliFailure::import_or_export_error(
        error,
        inputs,
        output,
        #[cfg(target_os = "linux")]
        version_report,
    )
}
