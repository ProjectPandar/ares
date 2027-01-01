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

fn finish_selected_prelude(
    (args_diag, diagnostics): (
        &mut crate::diagnostics::DiagnosticLog,
        std::cell::RefCell<crate::diagnostics::DiagnosticLog>,
    ),
    (timer, output, plate, sliced_plate): (
        Option<crate::direct_stl::time_limit::SliceTimer>,
        &Path,
        u32,
        &SlicedPlate,
    ),
    (upward_machines, downward_machines): (&[String], &[String]),
    slicedata: Option<&Path>,
) -> Result<(), CliFailure> {
    let mut log = diagnostics.borrow_mut();
    super::time_limit::check(timer, output, &mut log, plate, sliced_plate)?;
    drop(log);
    let tab_slicedata = diagnostics.borrow().debug_level() >= 4;
    let mut export_log = diagnostics.borrow_mut();
    let exported = crate::slice_cache::export(
        (slicedata, plate, output, sliced_plate, tab_slicedata),
        &mut export_log,
    );
    drop(export_log);
    exported.map_err(|failure| {
        failure
            .with_upward_report(upward_machines.to_vec())
            .with_downward_report(downward_machines.to_vec())
    })?;
    *args_diag = diagnostics.into_inner();
    Ok(())
}

#[cfg(target_os = "linux")]
pub(super) fn finish_selected(
    (args_diag, warnings, diagnostics, strict_mode, slicedata): (
        &mut crate::diagnostics::DiagnosticLog,
        &mut crate::PositionalWarnings,
        std::cell::RefCell<crate::diagnostics::DiagnosticLog>,
        bool,
        Option<&Path>,
    ),
    (timer, output, plate, sliced_plate): (
        Option<crate::direct_stl::time_limit::SliceTimer>,
        &Path,
        u32,
        &SlicedPlate,
    ),
    (upward_machines, downward_machines): (&[String], &[String]),
    report_only: bool,
) -> Result<Vec<crate::result_json::CliWarning>, CliFailure> {
    finish_selected_prelude(
        (args_diag, diagnostics),
        (timer, output, plate, sliced_plate),
        (upward_machines, downward_machines),
        slicedata,
    )?;
    let outcome_warnings = warnings.take();
    let success = crate::result_json::Success {
        strict_mode,
        output,
        plate,
        plate_index: plate,
        sliced_plate: sliced_plate.clone(),
        upward_machines,
        downward_machines,
    };
    if report_only {
        success.write_report_only(outcome_warnings.clone());
    } else {
        success.write(outcome_warnings.clone());
    }
    Ok(outcome_warnings)
}

#[cfg(not(target_os = "linux"))]
pub(super) fn finish_selected(
    (args_diag, warnings, diagnostics, strict_mode, slicedata): (
        &mut crate::diagnostics::DiagnosticLog,
        &mut crate::PositionalWarnings,
        std::cell::RefCell<crate::diagnostics::DiagnosticLog>,
        bool,
        Option<&Path>,
    ),
    (timer, output, plate, sliced_plate): (
        Option<crate::direct_stl::time_limit::SliceTimer>,
        &Path,
        u32,
        &SlicedPlate,
    ),
    (upward_machines, downward_machines): (&[String], &[String]),
    report_only: bool,
) -> Result<(), CliFailure> {
    let _ = (warnings, strict_mode, report_only);
    finish_selected_prelude(
        (args_diag, diagnostics),
        (timer, output, plate, sliced_plate),
        (upward_machines, downward_machines),
        slicedata,
    )
}
