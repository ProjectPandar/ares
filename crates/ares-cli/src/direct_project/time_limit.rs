use std::path::Path;

use ares_core::SlicedPlate;

use crate::{diagnostics::DiagnosticLog, direct_stl::time_limit::SliceTimer, failure::CliFailure};

pub(super) fn start(limit: i32) -> Option<SliceTimer> {
    SliceTimer::start(limit)
}

pub(super) fn check(
    timer: Option<SliceTimer>,
    output: &Path,
    diagnostics: &mut DiagnosticLog,
    plate: u32,
    report: &SlicedPlate,
) -> Result<(), CliFailure> {
    if let Some(timer) = timer {
        timer.check(output, diagnostics, &mut vec![(plate, report.clone())])?;
    }
    Ok(())
}
