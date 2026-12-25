use std::path::Path;

use crate::{diagnostics::DiagnosticLog, failure::CliFailure};

pub(super) fn admit_non_bbl(
    (is_bbl, repetitions, selection): (bool, Option<i32>, i32),
    (output, diagnostics): (&Path, &mut DiagnosticLog),
) -> Result<(), CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    if !is_bbl && selection > 0 && repetitions.unwrap_or(1) > 1 {
        diagnostics.error(format_args!(
            "Invalid params: can not set repetitions when slice all."
        ));
        return Err(CliFailure::invalid_parameters(
            #[cfg(target_os = "linux")]
            output,
            String::new(),
        ));
    }
    Ok(())
}
