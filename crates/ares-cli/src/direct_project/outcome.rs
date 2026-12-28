use std::path::Path;

use ares_core::SlicedPlate;

use super::context::DirectOutcome;
use crate::failure::CliFailure;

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
