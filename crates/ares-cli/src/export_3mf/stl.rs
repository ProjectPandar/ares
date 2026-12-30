use std::path::Path;

use crate::{
    args::DirectSliceArgs,
    direct_stl::{arrange::DirectArrangeArgs, clone_objects, skip_objects},
    failure::{
        CliFailure,
        plate::{is_plate_error, plate_failure},
    },
};
use ares_core::{
    CliSavedProjectTransform, ConfigOverrides, GenerationMetadata, ImportedStl,
    LoadSettingsRequest, SliceError, SlicedPlate,
};

mod context;
pub(super) use context::{flush_fallbacks, stl_context, stl_slice_request};

use super::options::ExportSliceOptions;

/// The options that `print->process()` and `export_gcode()` read for each plate.
#[derive(Clone, Copy)]
pub(super) struct PlateGate<'a> {
    pub(super) directory: Option<&'a Path>,
    pub(super) report: &'a Path,
    pub(super) no_check: bool,
    pub(super) strict: bool,
    pub(super) allow_mix_temp: bool,
}

impl PlateGate<'_> {
    pub(super) fn fail(
        &self,
        error: SliceError,
        (plate, report, completed): (u32, SlicedPlate, &mut Vec<(u32, SlicedPlate)>),
        log: &mut crate::diagnostics::DiagnosticLog,
    ) -> Result<SliceError, CliFailure> {
        if !is_plate_error(&error) {
            super::options::log_non_plate_error(log, self.directory, plate, &error);
            return Ok(error);
        }
        Err(plate_failure(
            error,
            self.report,
            (plate, report, std::mem::take(completed)),
            (log, self.directory, None),
            (self.no_check, self.strict),
        ))
    }
}

pub(super) fn import_models(
    inputs: Vec<(std::sync::Arc<Vec<u8>>, &str)>,
    transforms: &[CliSavedProjectTransform],
    obj: bool,
) -> Result<Vec<ImportedStl>, SliceError> {
    let mut models: Vec<ImportedStl> = inputs
        .into_iter()
        .map(|(bytes, name)| {
            let model = if obj {
                ImportedStl::from_obj(&bytes, name)?
            } else {
                ImportedStl::read(&bytes, name)
                    .map_err(|error| SliceError::ModelRead(Box::new(error)))?
            };
            let source_offset = model.source_offset();
            Ok(model.with_cli_source_offset(source_offset))
        })
        .collect::<Result<_, SliceError>>()?;
    crate::direct_stl::ground::apply_ordered(&mut models, transforms)?;
    Ok(models)
}

/// The options that change each imported model before the plates are built.
pub(super) fn apply_object_options(
    models: Vec<ImportedStl>,
    args: &mut DirectSliceArgs,
    report: &Path,
) -> Result<Vec<ImportedStl>, CliFailure> {
    let ensure_on_bed = args.ensure_on_bed == Some(true);
    let skip = skip_objects::matches_fresh_stl(&args.skip_objects);
    models
        .into_iter()
        .enumerate()
        .map(|(index, model)| {
            let clones =
                clone_objects::count((&args.clone_objects, index), &mut args.diagnostics, report)?;
            let slot = args
                .load_filament_ids
                .get(index)
                .copied()
                .filter(|&id| id > 0);
            Ok(model
                .with_cli_ensure_on_bed(ensure_on_bed)
                .with_cli_skip_fresh_stl(skip)
                .with_cli_filament_slot(slot)
                .with_cli_clone_count(clones))
        })
        .collect()
}

pub(super) async fn export_stl(
    (filename, models): (&str, Vec<ImportedStl>),
    (presets, overrides): (LoadSettingsRequest<'_>, &ConfigOverrides),
    (selection, placement, orient, arrange, uptodate, enable_timelapse): (
        Option<i32>,
        ares_core::Placement,
        bool,
        &DirectArrangeArgs,
        bool,
        bool,
    ),
    (sliced_plate, completed, gate, log, warnings): (
        &mut SlicedPlate,
        &mut Vec<(u32, SlicedPlate)>,
        PlateGate<'_>,
        &mut crate::diagnostics::DiagnosticLog,
        &mut crate::PositionalWarnings,
    ),
    slice_options: ExportSliceOptions<'_>,
) -> Result<Result<Vec<u8>, SliceError>, CliFailure> {
    let log = std::cell::RefCell::new(log);
    match ares_core::Project::cli_palette_diagnostics_for_settings(
        presets.settings,
        presets.filaments,
        presets.loaded_sources,
        overrides,
    ) {
        Ok(events) => log.borrow_mut().saved_project_diagnostics(events),
        Err(error) => return Ok(Err(error)),
    }
    let directory = gate.directory;
    let log_gcode =
        |event: ares_core::GCodeDiagnostic<'_>| log.borrow_mut().gcode_diagnostic(directory, event);
    let min_save = slice_options.min_save;
    let catalog = slice_options.catalog;
    let model_metadata = slice_options.model_metadata;
    let custom_gcodes = crate::custom_gcodes::read(
        slice_options.actions.load_custom_gcodes.as_deref(),
        slice_options.report,
        slice_options.actions.skip_modified_gcodes,
    )?;
    crate::downward::reject_stl_targets(slice_options.actions, slice_options.report, warnings)?;
    if let Some(selection) = selection
        && selection < 0
    {
        log.borrow_mut()
            .invalid_plate_selection(selection, models.len());
        return Ok(Err(SliceError::InvalidPlateSelection {
            selection,
            total: models.len(),
        }));
    }
    let inputs = models.len();
    let several = inputs > 1 || models.iter().any(|model| model.cli_clone_count() > 1);
    let unsliced = |models: &[ares_core::ImportedStl], presets, with_meta, custom| {
        ares_core::export_imported_stl_models_3mf_with_custom_gcodes(
            models,
            (presets, overrides),
            (placement, crate::orientation::diagnostic(orient), uptodate),
            (
                arrange.allow_rotations,
                arrange.align_to_y_axis,
                arrange.avoid_extrusion_cali_region,
                arrange.allow_multicolor_oneplate,
            ),
            (
                min_save,
                if with_meta { model_metadata } else { &[] },
                custom,
            ),
        )
    };
    if selection.is_none() && several {
        return Ok(unsliced(&models, presets, true, custom_gcodes.as_ref()));
    }
    let ([model], false) = (models.as_slice(), several) else {
        let fallback = (models.clone(), custom_gcodes.clone());
        let mut upward_report = Vec::new();
        let cli_models = models
            .iter()
            .cloned()
            .map(|model| ares_core::CliModel::Stl(Box::new(model)))
            .collect();
        let mut log_guard = log.borrow_mut();
        let run = super::models::SliceRun {
            filename,
            models: cli_models,
            presets,
            overrides,
            placement,
            orient,
            system_catalog: None,
            outputs: super::models::SliceOutputs {
                sliced_plate: &mut *sliced_plate,
                completed: &mut *completed,
                upward_report: &mut upward_report,
                pipe: slice_options.pipe,
                version_report: slice_options.report,
                warnings: &mut *warnings,
            },
            arrange,
            selection,
            enable_timelapse,
            transforms: &[],
            ensure_on_bed: false,
            gate,
            options: slice_options,
            diagnostics: &mut log_guard,
        };
        let result = super::models::export_sliced_models(run)?;
        return match result {
            Ok(super::models::ModelOutput::Sliced(bytes)) => Ok(Ok(bytes)),
            Ok(super::models::ModelOutput::Unselected) => {
                Ok(unsliced(&fallback.0, presets, true, fallback.1.as_ref()))
            }
            Err(error) => Ok(Err(error)),
        };
    };
    if selection.is_none_or(|plate| plate > 1) {
        return Ok(unsliced(
            std::slice::from_ref(model),
            presets,
            true,
            custom_gcodes.as_ref(),
        ));
    }
    let fallbacks = std::cell::RefCell::new(Vec::new());
    let log_slicedata = |event| fallbacks.borrow_mut().push(event);
    let mut progress = slice_options.pipe.begin_slice();
    let mut log_warning = |warning: &ares_core::ValidationWarning| {
        log.borrow_mut()
            .warning(format_args!("got warnings: {}", warning.message));
    };
    let context = crate::progress_pipe::with_callback(
        stl_context(arrange, slice_options, &gate, custom_gcodes)
            .with_enable_timelapse(enable_timelapse)
            .with_cli_repetitions(slice_options.cli_repetitions)
            .with_cli_slicedata_fallback(&log_slicedata)
            .with_validation_warning(&mut log_warning)
            .with_gcode_diagnostic(&log_gcode)
            .with_orientation_diagnostic(&crate::orientation::print),
        &mut progress,
    );
    let processed = ares_core::slice_stl_with_load_settings_for_export(
        model,
        stl_slice_request(
            filename,
            &presets,
            (placement, orient),
            sliced_plate,
            overrides,
        ),
        GenerationMetadata::default(),
        context,
    )
    .await;
    flush_fallbacks(fallbacks.into_inner(), *log.borrow_mut());
    let processed = processed.and_then(|processed| {
        super::archive::publish_plate(
            (gate.directory, None, *log.borrow_mut()),
            (1, &processed.gcode, sliced_plate),
            (gate.no_check, gate.strict),
        )?;
        Ok(processed)
    });
    let processed = match processed {
        Ok(processed) => processed,
        Err(error) => {
            let report = std::mem::take(sliced_plate);
            return Ok(Err(gate.fail(
                error,
                (1, report, completed),
                *log.borrow_mut(),
            )?));
        }
    };
    if slice_options.export_statistics
        && let Some(dir) = gate.directory.filter(|path| !path.as_os_str().is_empty())
    {
        crate::statistics::write_sidecar(
            &dir.join("plate_1.gcode"),
            &processed.result,
            1,
            sliced_plate,
        )?;
    }
    crate::slice_cache::export(
        (
            slice_options.export_slicedata,
            1,
            slice_options.report,
            sliced_plate,
            slice_options.tab_slicedata,
        ),
        *log.borrow_mut(),
    )?;
    slice_options.pipe.plate_finished();
    let repair_offset = processed
        .archive
        .as_ref()
        .map_or(0, |archive| archive.repair_id_offset());
    let first_object_id =
        ares_core::print_object_id(1, 1, placement != ares_core::Placement::None) + repair_offset;
    Ok(ares_core::export_sliced_3mf(
        &[],
        filename,
        processed,
        first_object_id,
        (min_save, catalog, model_metadata),
    ))
}
