use std::{fs, path::Path};

use ares_core::{GCodeProcessorResult, ProcessedGCode, SliceError, SlicedPlate};

use crate::failure::CliFailure;

pub(super) fn write(
    output: &Path,
    processed: ProcessedGCode,
    export: bool,
    (plate, report): (u32, &SlicedPlate),
    log: &mut crate::diagnostics::DiagnosticLog,
) -> Result<(), CliFailure> {
    crate::gcode_file_sink::write_gcode(None, output, &processed.gcode, log)?;
    if export {
        write_sidecar(output, &processed.result, plate, report)?;
    }
    Ok(())
}

pub(super) fn write_sidecar(
    output: &Path,
    result: &GCodeProcessorResult,
    plate: u32,
    report: &SlicedPlate,
) -> Result<(), CliFailure> {
    let bytes = result.statistics().to_json_bytes()?;
    write_sidecar_bytes(output, &bytes, plate, report)
}

pub(super) fn write_sidecar_bytes(
    output: &Path,
    bytes: &[u8],
    plate: u32,
    report: &SlicedPlate,
) -> Result<(), CliFailure> {
    let path = output.with_extension("statistics.json");
    fs::write(&path, bytes).map_err(|_| {
        CliFailure::statistics_write(
            plate,
            report,
            #[cfg(target_os = "linux")]
            output,
        )
    })?;
    Ok(())
}

pub(super) fn write_batch_plate_bytes(
    (directory, plate, bytes, report): (Option<&Path>, u32, Option<&[u8]>, &SlicedPlate),
    publish_failure: &mut Option<CliFailure>,
) -> Result<(), SliceError> {
    let (Some(directory), Some(bytes)) =
        (directory.filter(|path| !path.as_os_str().is_empty()), bytes)
    else {
        return Ok(());
    };
    if let Err(failure) = write_sidecar_bytes(
        &directory.join(format!("plate_{plate}.gcode")),
        bytes,
        plate,
        report,
    ) {
        *publish_failure = Some(failure);
        return Err(SliceError::InvalidInput(
            "statistics export failed".to_owned(),
        ));
    }
    Ok(())
}

pub(super) fn write_batch_plate(
    (directory, export, plate, result, report): (
        Option<&Path>,
        bool,
        u32,
        &GCodeProcessorResult,
        &SlicedPlate,
    ),
    publish_failure: &mut Option<CliFailure>,
) -> Result<(), SliceError> {
    let Some(directory) = directory.filter(|path| !path.as_os_str().is_empty()) else {
        return Ok(());
    };
    if !export {
        return Ok(());
    }
    if let Err(failure) = write_sidecar(
        &directory.join(format!("plate_{plate}.gcode")),
        result,
        plate,
        report,
    ) {
        *publish_failure = Some(failure);
        return Err(SliceError::InvalidInput(
            "statistics export failed".to_owned(),
        ));
    }
    Ok(())
}
