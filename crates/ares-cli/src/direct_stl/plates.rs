use std::path::Path;

use ares_core::{
    CliModel, LoadSettingsSliceRequest, SliceError, SlicedPlate, SlicedStlPlate, SlicerContext,
};

use crate::{
    diagnostics::DiagnosticLog,
    failure::{CliFailure, plate::stage_retained_gcode, slice_error_to_failure_staged, slicing},
};

use super::time_limit::SliceTimer;

pub(super) fn saved_catalog(
    args: &crate::args::DirectSliceArgs,
    models: &[CliModel],
) -> Result<Option<ares_core::PresetCatalogHandle>, CliFailure> {
    if !matches!(models.first(), Some(CliModel::Saved(_))) {
        return Ok(None);
    }
    let resources = crate::installed_resources::resolve(None)?;
    crate::project_presets::load_system_catalog(&resources, args.datadir.as_deref(), None).map(Some)
}

pub(super) fn slice_arranged(
    (input, output): (&Path, &Path),
    (diagnostics, no_check, strict, statistics): (&mut DiagnosticLog, bool, bool, bool),
    (models, request, system_catalog, selection, context): (
        Vec<CliModel>,
        LoadSettingsSliceRequest<'_>,
        Option<&ares_core::PresetCatalogHandle>,
        u32,
        SlicerContext<'_>,
    ),
    time_limit: i32,
    (completed, saved_diagnostics): (
        &mut Vec<(u32, SlicedPlate)>,
        &std::cell::RefCell<Vec<ares_core::SavedProjectDiagnostic>>,
    ),
) -> Result<(), CliFailure> {
    let failure = |failure: ares_core::StlPlateFailure,
                   diagnostics: &mut DiagnosticLog,
                   completed: &mut Vec<(u32, SlicedPlate)>| {
        for event in saved_diagnostics.borrow_mut().drain(..) {
            diagnostics.saved_project_diagnostic(event);
        }
        slice_failure(
            (input, output),
            (diagnostics, no_check),
            *failure.error,
            (failure.plate, failure.report.as_deref()),
            None,
        )
        .with_stl_reports(
            (failure.plate, failure.print_settings),
            std::mem::take(completed),
        )
    };
    let mut timer = SliceTimer::start(time_limit);
    let plates = ares_core::slice_stl_models_with_load_settings(
        models,
        request,
        (system_catalog, selection),
        context,
        (statistics, false),
    )
    .map_err(|error| failure(error, diagnostics, completed))?;
    for plate in plates {
        let plate = plate.map_err(|error| failure(error, diagnostics, completed))?;
        let id = plate.id;
        publish(
            (input, output),
            (diagnostics, no_check, strict),
            plate,
            (statistics, timer),
            (completed, saved_diagnostics),
        )
        .map_err(|error| error.with_stl_reports((id, None), std::mem::take(completed)))?;
        timer = SliceTimer::start(time_limit);
    }
    Ok(())
}

pub(super) fn slice_failure(
    (input, output): (&Path, &Path),
    (diagnostics, no_check): (&mut DiagnosticLog, bool),
    mut error: SliceError,
    (plate, report): (u32, Option<&SlicedPlate>),
    filename: Option<&Result<String, String>>,
) -> CliFailure {
    let upward = report
        .map(|report| report.upward_machines.clone())
        .unwrap_or_default();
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
        return if upward.is_empty() {
            failure
        } else {
            failure.with_upward_report(upward)
        };
    }
    let directory = output.parent();
    if directory.is_some_and(|parent| !parent.as_os_str().is_empty())
        && let Some(write_error) = stage_retained_gcode(
            &error,
            filename,
            &output.with_file_name(format!("plate_{plate}.gcode")),
            diagnostics,
        )
    {
        error = write_error;
    }
    diagnostics.prepare_slicing_output_parent(directory, &mut error);
    diagnostics.project_slice_error(directory, plate, &error);
    #[cfg(target_os = "linux")]
    let detail = slicing::raw_validation_detail(&error, no_check);
    #[cfg(not(target_os = "linux"))]
    let _ = no_check;
    let failure = match error {
        SliceError::EmptySelectedPlate => CliFailure::empty_selected_import(input, output, error),
        SliceError::ModelRead(_) => CliFailure::invalid_model_input(
            input,
            #[cfg(target_os = "linux")]
            output,
        ),
        error => slice_error_to_failure_staged(
            error,
            output,
            #[cfg(target_os = "linux")]
            plate,
        ),
    };
    #[cfg(target_os = "linux")]
    let failure = failure.with_validation_detail(detail);
    if upward.is_empty() {
        failure
    } else {
        failure.with_upward_report(upward)
    }
}

pub(super) fn publish(
    (input, output): (&Path, &Path),
    (diagnostics, no_check, strict): (&mut DiagnosticLog, bool, bool),
    SlicedStlPlate {
        id,
        processed,
        report,
    }: SlicedStlPlate,
    (statistics, timer): (bool, Option<SliceTimer>),
    (completed, saved_diagnostics): (
        &mut Vec<(u32, SlicedPlate)>,
        &std::cell::RefCell<Vec<ares_core::SavedProjectDiagnostic>>,
    ),
) -> Result<(), CliFailure> {
    slicing::check_direct(
        (diagnostics, no_check, strict),
        #[cfg(target_os = "linux")]
        output,
        (id, &report),
        &report.upward_machines,
    )?;
    let gcode = output.with_file_name(format!("plate_{id}.gcode"));
    let mut deferred = Vec::new();
    for event in saved_diagnostics.borrow_mut().drain(..) {
        if matches!(
            event,
            ares_core::SavedProjectDiagnostic::MissingNozzleGroup { .. }
        ) {
            deferred.push(event);
        } else {
            diagnostics.saved_project_diagnostic(event);
        }
    }
    if gcode
        .parent()
        .is_some_and(|parent| !parent.as_os_str().is_empty())
    {
        if let Err(error) =
            crate::gcode_file_sink::write_gcode(None, &gcode, &processed.gcode, diagnostics)
        {
            let error = crate::gcode_file_sink::export_error(error, id, &report);
            return Err(slice_failure(
                (input, output),
                (diagnostics, no_check),
                error,
                (id, Some(&report)),
                None,
            ));
        }
        if statistics {
            crate::statistics::write_sidecar(&gcode, &processed.result, id, &report)?;
        }
    }
    for event in deferred {
        diagnostics.saved_project_diagnostic(event);
    }
    completed.push((id, report));
    if let Some(timer) = timer {
        timer.check(output, diagnostics, completed)?;
    }
    Ok(())
}

pub(super) fn export_slicedata(
    args: &mut crate::args::DirectSliceArgs,
    output: &Path,
    completed: &[(u32, SlicedPlate)],
) -> Result<(), CliFailure> {
    let dir = args.slice_export_slicedata().map(Path::to_path_buf);
    let verbose = args.diagnostics.debug_level() >= 4;
    for (plate, report) in completed {
        crate::slice_cache::export(
            (dir.as_deref(), *plate, output, report, verbose),
            &mut args.diagnostics,
        )?;
    }
    Ok(())
}

#[cfg(target_os = "linux")]
pub(super) fn write_result(
    output: &Path,
    selection: (u32, bool),
    warnings: Vec<crate::result_json::CliWarning>,
    sliced_plate: &SlicedPlate,
    completed: &[(u32, SlicedPlate)],
) {
    let upward_machines = if !sliced_plate.upward_machines.is_empty() {
        sliced_plate.upward_machines.as_slice()
    } else {
        completed
            .iter()
            .find_map(|(_, report)| {
                (!report.upward_machines.is_empty()).then_some(report.upward_machines.as_slice())
            })
            .unwrap_or(&[])
    };
    crate::result_json::write_plate_batch(
        output,
        selection,
        warnings,
        (upward_machines, &[]),
        completed,
    );
}
