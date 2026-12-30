use std::path::Path;

use ares_core::{CliModel, ConfigOverrides, LoadSettingsRequest, SliceError, SlicedPlate};

use crate::failure::CliFailure;

use super::{
    options::ExportSliceOptions,
    stl::{PlateGate, flush_fallbacks, stl_context, stl_slice_request},
};

mod run;
pub(super) use run::{ModelRun, run_models};

pub(super) struct SliceOutputs<'a> {
    pub sliced_plate: &'a mut SlicedPlate,
    pub completed: &'a mut Vec<(u32, SlicedPlate)>,
    pub upward_report: &'a mut Vec<String>,
    pub pipe: &'a crate::progress_pipe::ProgressPipe,
    pub version_report: &'a Path,
    pub warnings: &'a mut crate::PositionalWarnings,
}

pub(super) enum ModelOutput {
    Sliced(Vec<u8>),
    Unselected,
}

pub(super) struct SliceRun<'a> {
    pub filename: &'a str,
    pub models: Vec<CliModel>,
    pub presets: LoadSettingsRequest<'a>,
    pub overrides: &'a ConfigOverrides,
    pub placement: ares_core::Placement,
    pub orient: bool,
    pub system_catalog: Option<&'a ares_core::PresetCatalogHandle>,
    pub outputs: SliceOutputs<'a>,
    pub arrange: &'a crate::direct_stl::arrange::DirectArrangeArgs,
    pub selection: Option<i32>,
    pub enable_timelapse: bool,
    pub transforms: &'a [ares_core::CliSavedProjectTransform],
    pub ensure_on_bed: bool,
    pub gate: PlateGate<'a>,
    pub options: ExportSliceOptions<'a>,
    pub diagnostics: &'a mut crate::diagnostics::DiagnosticLog,
}

fn attach_upward(failure: CliFailure, upward: Vec<String>) -> CliFailure {
    if upward.is_empty() {
        failure
    } else {
        failure.with_upward_report(upward)
    }
}

pub(super) fn export_sliced_models(
    run: SliceRun<'_>,
) -> Result<Result<ModelOutput, SliceError>, CliFailure> {
    let SliceRun {
        filename,
        models,
        presets,
        overrides,
        placement,
        orient,
        system_catalog,
        outputs,
        arrange,
        selection,
        enable_timelapse,
        transforms,
        ensure_on_bed,
        gate,
        options: slice_options,
        diagnostics,
    } = run;
    let SliceOutputs {
        sliced_plate,
        completed,
        upward_report,
        pipe: _,
        version_report: _,
        warnings,
    } = outputs;
    let custom_gcodes = crate::custom_gcodes::read(
        slice_options.actions.load_custom_gcodes.as_deref(),
        slice_options.report,
        slice_options.actions.skip_modified_gcodes,
    )?;
    crate::downward::reject_stl_targets(slice_options.actions, slice_options.report, warnings)?;
    let log = std::cell::RefCell::new(diagnostics);
    let fallbacks = std::cell::RefCell::new(Vec::new());
    let log_slicedata = |event| fallbacks.borrow_mut().push(event);
    let mut log_warning = |warning: &ares_core::ValidationWarning| {
        log.borrow_mut()
            .warning(format_args!("got warnings: {}", warning.message));
    };
    let directory = gate.directory;
    let log_gcode =
        |event: ares_core::GCodeDiagnostic<'_>| log.borrow_mut().gcode_diagnostic(directory, event);
    let mut progress = slice_options.pipe.begin_slice();
    let context = crate::progress_pipe::with_callback(
        stl_context(arrange, slice_options, &gate, custom_gcodes)
            .with_cli_repetitions(slice_options.cli_repetitions)
            .with_enable_timelapse(enable_timelapse)
            .with_cli_saved_transforms(transforms)
            .with_cli_ensure_on_bed(ensure_on_bed)
            .with_cli_slicedata_fallback(&log_slicedata)
            .with_validation_warning(&mut log_warning)
            .with_gcode_diagnostic(&log_gcode)
            .with_orientation_diagnostic(&crate::orientation::print),
        &mut progress,
    );
    let input_count = models.len();
    let sliced = ares_core::slice_stl_models_with_load_settings(
        models,
        stl_slice_request(
            filename,
            &presets,
            (placement, orient),
            &mut SlicedPlate::default(),
            overrides,
        ),
        (system_catalog, selection.unwrap_or(0) as u32),
        context,
        (false, true),
    );
    let fail = |failure: ares_core::StlPlateFailure,
                completed: &mut Vec<(u32, SlicedPlate)>,
                log: &mut crate::diagnostics::DiagnosticLog,
                upward_report: &mut Vec<String>|
     -> Result<SliceError, CliFailure> {
        let report = failure.report.map(|report| *report).unwrap_or_default();
        if upward_report.is_empty() && !report.upward_machines.is_empty() {
            upward_report.clone_from(&report.upward_machines);
        }
        let upward = report.upward_machines.clone();
        gate.fail(*failure.error, (failure.plate, report, completed), log)
            .map_err(|failure| attach_upward(failure, upward))
    };
    let sliced = match sliced {
        Ok(sliced) => sliced,
        Err(failure) => {
            flush_fallbacks(
                std::mem::take(&mut *fallbacks.borrow_mut()),
                *log.borrow_mut(),
            );
            let error = fail(failure, completed, *log.borrow_mut(), upward_report)?;
            return Ok(Err(error));
        }
    };
    let mut plates = Vec::new();
    for plate in sliced {
        flush_fallbacks(
            std::mem::take(&mut *fallbacks.borrow_mut()),
            *log.borrow_mut(),
        );
        let plate = match plate {
            Ok(plate) => plate,
            Err(failure) => {
                let error = fail(failure, completed, *log.borrow_mut(), upward_report)?;
                return Ok(Err(error));
            }
        };
        if let Err(error) = super::archive::publish_plate(
            (gate.directory, None, *log.borrow_mut()),
            (plate.id, &plate.processed.gcode, &plate.report),
            (gate.no_check, gate.strict),
        ) {
            if upward_report.is_empty() && !plate.report.upward_machines.is_empty() {
                upward_report.clone_from(&plate.report.upward_machines);
            }
            let upward = plate.report.upward_machines.clone();
            let error = gate
                .fail(
                    error,
                    (plate.id, plate.report, completed),
                    *log.borrow_mut(),
                )
                .map_err(|failure| attach_upward(failure, upward))?;
            return Ok(Err(error));
        }
        if slice_options.export_statistics
            && let Some(dir) = gate.directory.filter(|path| !path.as_os_str().is_empty())
        {
            crate::statistics::write_sidecar(
                &dir.join(format!("plate_{}.gcode", plate.id)),
                &plate.processed.result,
                plate.id,
                &plate.report,
            )?;
        }
        crate::slice_cache::export(
            (
                slice_options.export_slicedata,
                plate.id,
                slice_options.report,
                &plate.report,
                slice_options.tab_slicedata,
            ),
            *log.borrow_mut(),
        )?;
        completed.push((plate.id, plate.report.clone()));
        slice_options.pipe.plate_finished();
        plates.push(plate);
    }
    flush_fallbacks(
        std::mem::take(&mut *fallbacks.borrow_mut()),
        *log.borrow_mut(),
    );
    if plates.is_empty() {
        return Ok(Ok(ModelOutput::Unselected));
    }
    if let Some(plate) = plates.first() {
        *sliced_plate = plate.report.clone();
    }
    if upward_report.is_empty() && !sliced_plate.upward_machines.is_empty() {
        upward_report.clone_from(&sliced_plate.upward_machines);
    }
    Ok(ares_core::export_arranged_sliced_3mf(
        (plates, input_count),
        slice_options.catalog,
        slice_options.model_metadata,
        (
            slice_options.min_save,
            placement == ares_core::Placement::Arrange,
        ),
    )
    .map(ModelOutput::Sliced))
}
