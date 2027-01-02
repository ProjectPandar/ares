use std::io::{self, Write};
#[cfg(target_os = "linux")]
use std::path::Path;

use ares_core::SliceError;

use crate::failure::CliFailure;

pub(super) fn info_failure(
    error: SliceError,
    #[cfg(target_os = "linux")] output: &Path,
) -> CliFailure {
    let detail = match &error {
        SliceError::RepetitionsOfAllPlates
        | SliceError::RepetitionsPlateOutOfRange { .. }
        | SliceError::InvalidScaleRatio(_)
        | SliceError::InvalidRotationAngle(_)
        | SliceError::InvalidPlateSelection { .. } => String::new(),
        _ => format!("{error}\n"),
    };
    CliFailure::invalid_parameters(
        #[cfg(target_os = "linux")]
        output,
        detail,
    )
}

pub(crate) fn print_text(text: &str) -> Result<(), CliFailure> {
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    stdout.write_all(text.as_bytes())?;
    stdout.flush()?;
    Ok(())
}
