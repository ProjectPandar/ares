use std::{
    io::{self, Write},
    path::Path,
};

use crate::{diagnostics::DiagnosticLog, failure::CliFailure};

pub(crate) fn write(
    destination: &Path,
    json: &[u8],
    log: Option<&DiagnosticLog>,
) -> Result<(), CliFailure> {
    if destination == Path::new("-") {
        io::stdout().lock().write_all(json)?;
        return Ok(());
    }
    // ConfigBase::save_to_json serializes before replacing the destination and
    // logs a failed write without failing the action (`Config.cpp:1546-1554`).
    let parent = destination
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let result = (|| -> io::Result<()> {
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        file.write_all(json)?;
        file.persist(destination).map_err(|error| error.error)?;
        Ok(())
    })();
    if let Err(error) = result
        && let Some(log) = log
    {
        let detail = error.to_string();
        let reason = detail
            .split_once(" (os error ")
            .map_or(detail.as_str(), |(reason, _)| reason);
        log.error_ref(format_args!(
            "save_to_json: failed to save config to {}: {reason}",
            destination.display()
        ));
    }
    Ok(())
}
