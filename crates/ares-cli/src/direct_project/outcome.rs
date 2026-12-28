use std::path::Path;

use ares_core::{SliceError, SlicedPlate};

use super::context::DirectOutcome;
use crate::{diagnostics::DiagnosticLog, failure::CliFailure};

pub(super) struct AdmitReports<'a> {
    pub(super) filename: Option<&'a Result<String, String>>,
    pub(super) embedded: bool,
    pub(super) upward: &'a [String],
    pub(super) downward: &'a [String],
}

pub(super) fn admit<'a>(
    outcome: Result<DirectOutcome<'a>, SliceError>,
    (output, directory, plate, sliced_plate): (&Path, Option<&Path>, u32, &SlicedPlate),
    (diagnostics, no_check, strict): (&mut DiagnosticLog, bool, bool),
    reports: AdmitReports<'_>,
) -> Result<DirectOutcome<'a>, CliFailure> {
    if matches!(&outcome, Ok(_) | Err(SliceError::SlicingWarningsRejected)) {
        crate::failure::slicing::check_direct(
            (diagnostics, no_check, strict),
            #[cfg(target_os = "linux")]
            output,
            (plate, sliced_plate),
            reports.upward,
        )
        .map_err(|failure| failure.with_downward_report(reports.downward.to_vec()))?;
    }
    outcome.map_err(|error| {
        crate::failure::slicing::selected_failure(
            error,
            output,
            (plate, sliced_plate),
            (diagnostics, directory, no_check),
            (reports.filename, reports.embedded),
        )
        .with_upward_report(reports.upward.to_vec())
        .with_downward_report(reports.downward.to_vec())
    })
}

pub(super) fn finish(
    outcome: DirectOutcome<'_>,
    (directory, statistics, output, plate, sliced_plate): (
        Option<&Path>,
        bool,
        &Path,
        u32,
        &SlicedPlate,
    ),
    log: &mut crate::diagnostics::DiagnosticLog,
    prepare: impl FnOnce(&mut crate::diagnostics::DiagnosticLog) -> std::io::Result<()>,
) -> Result<(), CliFailure> {
    match outcome {
        DirectOutcome::Buffered(processed) => {
            if directory.is_some() {
                prepare(log)?;
                crate::statistics::write(
                    output,
                    processed,
                    statistics,
                    (plate, sliced_plate),
                    log,
                )?;
            }
        }
        DirectOutcome::Streamed(streamed, sink) => {
            sink.commit()?;
            if directory.is_some() && statistics {
                crate::statistics::write_sidecar(output, &streamed.result, plate, sliced_plate)?;
            }
        }
        DirectOutcome::ReportOnly => {}
    }
    Ok(())
}

pub(super) fn fill_report_config(project: &ares_core::CliPresetProject, report: &mut SlicedPlate) {
    if let Some(settings) = project.project().map(|project| project.settings()) {
        report.layer_height = f64::from(settings.process.object.layer_height.0 as f32);
        report.wall_loops = settings.process.region.wall_loops.0;
        report.sparse_infill_density =
            f64::from(settings.process.region.sparse_infill_density.0 as f32);
    }
}
