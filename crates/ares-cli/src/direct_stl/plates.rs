use std::path::Path;

use ares_core::{
    ImportedStl, LoadSettingsSliceRequest, SliceError, SlicedPlate, SlicedStlPlate, SlicerContext,
};

use crate::{
    diagnostics::DiagnosticLog,
    failure::{CliFailure, slice_error_to_failure, slicing},
};

use super::time_limit::SliceTimer;

pub(super) fn slice_arranged(
    (input, output): (&Path, &Path),
    (diagnostics, no_check, strict, statistics): (&mut DiagnosticLog, bool, bool, bool),
    (models, request, selection, context): (
        Vec<ImportedStl>,
        LoadSettingsSliceRequest<'_>,
        u32,
        SlicerContext<'_>,
    ),
    time_limit: i32,
    completed: &mut Vec<(u32, SlicedPlate)>,
) -> Result<(), CliFailure> {
    let failure = |failure: ares_core::StlPlateFailure,
                   diagnostics: &mut DiagnosticLog,
                   completed: &mut Vec<(u32, SlicedPlate)>| {
        slice_failure(
            (input, output),
            diagnostics,
            *failure.error,
            (failure.plate, failure.report.as_deref()),
        )
        .with_stl_reports(
            (failure.plate, failure.print_settings),
            std::mem::take(completed),
        )
    };
    let mut timer = SliceTimer::start(time_limit);
    let plates = ares_core::slice_stl_models_with_load_settings(
        models, request, selection, context, statistics,
    )
    .map_err(|error| failure(error, diagnostics, completed))?;
    for plate in plates {
        let plate = plate.map_err(|error| failure(error, diagnostics, completed))?;
        let id = plate.id;
        publish(
            output,
            (diagnostics, no_check, strict),
            plate,
            (statistics, timer),
            completed,
        )
        .map_err(|error| error.with_stl_reports((id, None), std::mem::take(completed)))?;
        timer = SliceTimer::start(time_limit);
    }
    Ok(())
}

pub(super) fn slice_failure(
    (input, output): (&Path, &Path),
    diagnostics: &mut DiagnosticLog,
    error: SliceError,
    (plate, report): (u32, Option<&SlicedPlate>),
) -> CliFailure {
    if let Some(_report) = report
        && let Some(failure) = slicing::path_conflict(
            &error,
            diagnostics,
            #[cfg(target_os = "linux")]
            output,
            plate,
            #[cfg(target_os = "linux")]
            _report,
        )
    {
        return failure;
    }
    match &error {
        SliceError::TriangleCountExceedsLimit { count, limit } => {
            // OrcaSlicer.cpp:6639 writes to the file sink, not to stderr.
            diagnostics.error(format_args!(
                "plate {plate}: triangle count {count} exceeds the limit:{limit}"
            ));
        }
        // OrcaSlicer.cpp:7009–7016 preserves any trailing LF in err.string.
        SliceError::Validate { message, .. }
        | SliceError::FilamentsDifferentTemperature { message, .. }
        | SliceError::SequentialPrintCollision { message, .. }
        | SliceError::LayeredPrintCollision { message, .. } => {
            diagnostics.error(format_args!("got error when validate: {message}"));
        }
        _ => diagnostics.volume_error(plate, &error),
    }
    match error {
        SliceError::ModelRead(_) => CliFailure::invalid_model_input(
            input,
            #[cfg(target_os = "linux")]
            output,
        ),
        error => slice_error_to_failure(
            error,
            output,
            #[cfg(target_os = "linux")]
            plate,
        ),
    }
}

pub(super) fn publish(
    output: &Path,
    (diagnostics, no_check, strict): (&mut DiagnosticLog, bool, bool),
    SlicedStlPlate {
        id,
        processed,
        report,
    }: SlicedStlPlate,
    (statistics, timer): (bool, Option<SliceTimer>),
    completed: &mut Vec<(u32, SlicedPlate)>,
) -> Result<(), CliFailure> {
    slicing::check_direct(
        (diagnostics, no_check, strict),
        #[cfg(target_os = "linux")]
        output,
        (id, &report),
        &[],
    )?;
    crate::statistics::write(
        &output.with_file_name(format!("plate_{id}.gcode")),
        processed,
        statistics,
        id,
    )?;
    completed.push((id, report));
    if let Some(timer) = timer {
        timer.check(output, diagnostics, completed)?;
    }
    Ok(())
}

#[cfg(target_os = "linux")]
pub(super) fn write_result(
    output: &Path,
    selection: (u32, bool),
    completed: &[(u32, SlicedPlate)],
) {
    crate::result_json::write_plate_batch(output, selection, Vec::new(), (&[], &[]), completed);
}
