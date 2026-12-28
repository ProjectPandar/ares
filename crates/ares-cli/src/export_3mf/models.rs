use std::{path::Path, sync::Arc};

use ares_core::{
    CliModel, ConfigOverrides, ImportedStl, LoadSettingsRequest, SliceError, SlicedPlate,
};

use crate::{
    args::DirectSliceArgs,
    direct_stl::{clone_objects, repetitions, skip_objects},
    failure::CliFailure,
};

use super::{
    options::ExportSliceOptions,
    stl::{PlateGate, flush_fallbacks, stl_context, stl_slice_request},
};

pub(super) fn run_single_amf_sliced(
    args: &mut DirectSliceArgs,
    (bytes, filename): (&[u8], &str),
    (presets, overrides): (LoadSettingsRequest<'_>, &ConfigOverrides),
    (placement, orient, technology): (ares_core::Placement, bool, Result<(), CliFailure>),
    (sliced_plate, completed, pipe, version_report): (
        &mut SlicedPlate,
        &mut Vec<(u32, SlicedPlate)>,
        &crate::progress_pipe::ProgressPipe,
        &Path,
    ),
) -> Result<Result<Vec<u8>, SliceError>, CliFailure> {
    let resources = crate::installed_resources::resolve(None)?;
    let catalog = crate::project_presets::sliced_export_catalog(&resources, None, None)?;
    if let Some(message) = args.saved_transform.take_ground_error() {
        return Err(crate::direct_stl::ground::parse_failure_logged(
            message,
            version_report,
            &mut args.diagnostics,
        ));
    }
    technology?;
    if args.uptodate {
        args.diagnostics
            .variant_misses(None, (presets.settings, presets.loaded_sources));
    }
    let (model, use_inches) = if filename.to_ascii_lowercase().ends_with(".drc") {
        match ares_core::CliModel::drc(bytes, filename) {
            Ok(model) => (model, false),
            Err(error) => return Ok(Err(error)),
        }
    } else {
        match ares_core::CliModel::amf(bytes, filename) {
            Ok((model, use_inches)) => (model, use_inches),
            Err(error) => return Ok(Err(error)),
        }
    };
    repetitions::admit_model(
        args,
        version_report,
        use_inches && args.selection == Some(1),
    )?;
    let active_repetitions = repetitions::active(args.repetitions);
    let placement = if use_inches && active_repetitions {
        ares_core::Placement::Arrange
    } else if use_inches && !args.arrange.forced() {
        ares_core::Placement::None
    } else {
        placement
    };
    export_sliced_models(
        (filename, vec![model], 1),
        (presets, overrides),
        (args, placement, orient),
        (sliced_plate, completed, pipe, version_report),
        (None, catalog.as_ref()),
    )
}

pub(super) struct MixedInputs<'a> {
    pub inputs: &'a [(Arc<Vec<u8>>, &'a str)],
    pub admission: &'a mut crate::first_3mf::Admission,
}

pub(super) struct SliceOutputs<'a> {
    pub sliced_plate: &'a mut SlicedPlate,
    pub completed: &'a mut Vec<(u32, SlicedPlate)>,
    pub upward_report: &'a mut Vec<String>,
    pub pipe: &'a crate::progress_pipe::ProgressPipe,
    pub version_report: &'a Path,
}

pub(super) fn run_mixed_sliced(
    args: &mut DirectSliceArgs,
    mixed: MixedInputs<'_>,
    (presets, overrides): (LoadSettingsRequest<'_>, &ConfigOverrides),
    (placement, orient, technology, first_saved_multi): (
        ares_core::Placement,
        bool,
        Result<(), CliFailure>,
        bool,
    ),
    outputs: SliceOutputs<'_>,
) -> Result<Result<Vec<u8>, SliceError>, CliFailure> {
    let MixedInputs { inputs, admission } = mixed;
    let SliceOutputs {
        sliced_plate,
        completed,
        upward_report,
        pipe,
        version_report,
    } = outputs;
    let resources = crate::installed_resources::resolve(None)?;
    let catalog = crate::project_presets::sliced_export_catalog(&resources, None, None)?;
    if let Some(message) = args.saved_transform.take_ground_error() {
        return Err(crate::direct_stl::ground::parse_failure_logged(
            message,
            version_report,
            &mut args.diagnostics,
        ));
    }
    technology?;
    if args.uptodate {
        args.diagnostics
            .variant_misses(None, (presets.settings, presets.loaded_sources));
    }
    let ensure_on_bed = args.ensure_on_bed == Some(true);
    let skip = skip_objects::matches_fresh_stl(&args.skip_objects);
    let selection = args.selection.and_then(|plate| u32::try_from(plate).ok());
    let system_catalog = if first_saved_multi {
        let source = match admission.project() {
            Some(project) => match project.upward_source() {
                Ok(source) => source,
                Err(error) => return Ok(Err(error)),
            },
            None => None,
        };
        Some(crate::project_presets::load_system_catalog(
            &resources,
            args.datadir.as_deref(),
            source,
        )?)
    } else {
        None
    };
    let mut cli_models = Vec::with_capacity(inputs.len());
    for (index, (bytes, filename)) in inputs.iter().enumerate() {
        let clones = clone_objects::count(
            (&args.clone_objects, index),
            &mut args.diagnostics,
            version_report,
        )?;
        let slot = args
            .load_filament_ids
            .get(index)
            .copied()
            .filter(|&id| id > 0);
        let lower = filename.to_ascii_lowercase();
        let model = if lower.ends_with(".stl") {
            let mut stl = match ImportedStl::read(bytes, filename) {
                Ok(stl) => stl,
                Err(error) => return Ok(Err(SliceError::ModelRead(Box::new(error)))),
            };
            if args.repair == Some(true)
                && let Err(error) = stl.repair_volume()
            {
                return Ok(Err(error));
            }
            let offset = stl.source_offset();
            CliModel::Stl(Box::new(
                stl.with_cli_source_offset(offset)
                    .with_cli_ensure_on_bed(ensure_on_bed)
                    .with_cli_skip_fresh_stl(skip)
                    .with_cli_filament_slot(slot)
                    .with_cli_clone_count(clones),
            ))
        } else if lower.ends_with(".obj") {
            match CliModel::obj(bytes, filename) {
                Ok(model) => model.with_cli_objects(slot, clones),
                Err(error) => return Ok(Err(error)),
            }
        } else if lower.ends_with(".amf") {
            match CliModel::amf(bytes, filename) {
                Ok((model, _)) => model.with_cli_objects(slot, clones),
                Err(error) => return Ok(Err(error)),
            }
        } else if lower.ends_with(".drc") {
            match CliModel::drc(bytes, filename) {
                Ok(model) => model.with_cli_objects(slot, clones),
                Err(error) => return Ok(Err(error)),
            }
        } else {
            match CliModel::plain_3mf_selected(bytes, filename, index == 0, selection) {
                Ok(model) => model.with_cli_objects(slot, clones),
                Err(error) => return Ok(Err(error)),
            }
        };
        cli_models.push(model);
    }
    let bbl_like = matches!(
        cli_models.last(),
        Some(CliModel::Amf {
            use_inches: true,
            ..
        })
    );
    repetitions::admit_model(args, version_report, bbl_like && args.selection == Some(1))?;
    let result = export_sliced_models(
        (inputs[0].1, cli_models, inputs.len()),
        (presets, overrides),
        (args, placement, orient),
        (sliced_plate, completed, pipe, version_report),
        (system_catalog.as_ref(), catalog.as_ref()),
    )?;
    if upward_report.is_empty() && !sliced_plate.upward_machines.is_empty() {
        upward_report.clone_from(&sliced_plate.upward_machines);
    }
    Ok(result)
}

pub(super) fn export_sliced_models(
    (filename, models, input_count): (&str, Vec<CliModel>, usize),
    (presets, overrides): (LoadSettingsRequest<'_>, &ConfigOverrides),
    (args, placement, orient): (&mut DirectSliceArgs, ares_core::Placement, bool),
    (sliced_plate, completed, pipe, version_report): (
        &mut SlicedPlate,
        &mut Vec<(u32, SlicedPlate)>,
        &crate::progress_pipe::ProgressPipe,
        &Path,
    ),
    (system_catalog, catalog): (
        Option<&ares_core::PresetCatalogHandle>,
        Option<&ares_core::PresetCatalogHandle>,
    ),
) -> Result<Result<Vec<u8>, SliceError>, CliFailure> {
    let metadata = args.model_metadata();
    let export_slicedata = args.slice_export_slicedata().map(Path::to_path_buf);
    let load_slicedata = args.slice_load_slicedata().map(Path::to_path_buf);
    let tab_slicedata = args.diagnostics.debug_level() >= 4;
    let strict = args.strict_enabled();
    let no_check = args.slice_no_check();
    let allow_mix_temp = args.allow_mix_temp;
    let min_save = args.min_save;
    let gate = PlateGate {
        directory: args.outputdir.as_deref(),
        report: version_report,
        no_check,
        strict,
        allow_mix_temp,
    };
    let slice_options = ExportSliceOptions {
        actions: &args.project_actions,
        report: version_report,
        export_slicedata: export_slicedata.as_deref(),
        load_slicedata: load_slicedata.as_deref(),
        tab_slicedata,
        export_statistics: args.export_statistics,
        min_save,
        catalog,
        model_metadata: &metadata,
        pipe,
    };
    let custom_gcodes = crate::custom_gcodes::read(
        slice_options.actions.load_custom_gcodes.as_deref(),
        slice_options.report,
        slice_options.actions.skip_modified_gcodes,
    )?;
    crate::downward::reject_stl_targets(slice_options.actions, slice_options.report)?;
    let log = std::cell::RefCell::new(&mut args.diagnostics);
    let fallbacks = std::cell::RefCell::new(Vec::new());
    let log_slicedata = |event| fallbacks.borrow_mut().push(event);
    let mut log_warning = |warning: &ares_core::ValidationWarning| {
        log.borrow_mut()
            .warning(format_args!("got warnings: {}", warning.message));
    };
    let mut progress = slice_options.pipe.begin_slice();
    let context = crate::progress_pipe::with_callback(
        stl_context(&args.arrange, slice_options, &gate, custom_gcodes)
            .with_enable_timelapse(args.enable_timelapse)
            .with_cli_repetitions(args.repetitions.unwrap_or(1))
            .with_cli_saved_transforms(args.saved_transform.ordered())
            .with_cli_ensure_on_bed(args.ensure_on_bed == Some(true))
            .with_cli_slicedata_fallback(&log_slicedata)
            .with_validation_warning(&mut log_warning)
            .with_orientation_diagnostic(&crate::orientation::print),
        &mut progress,
    );
    let sliced = ares_core::slice_stl_models_with_load_settings(
        models,
        stl_slice_request(
            filename,
            &presets,
            (placement, orient),
            &mut SlicedPlate::default(),
            overrides,
        ),
        (system_catalog, args.selection.unwrap_or(0) as u32),
        context,
        (false, true),
    );
    let fail = |failure: ares_core::StlPlateFailure,
                completed: &mut Vec<(u32, SlicedPlate)>,
                log: &mut crate::diagnostics::DiagnosticLog| {
        let report = failure.report.map(|report| *report).unwrap_or_default();
        gate.fail(*failure.error, (failure.plate, report, completed), log)
    };
    let sliced = match sliced {
        Ok(sliced) => sliced,
        Err(failure) => {
            flush_fallbacks(
                std::mem::take(&mut *fallbacks.borrow_mut()),
                *log.borrow_mut(),
            );
            return Ok(Err(fail(failure, completed, *log.borrow_mut())?));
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
            Err(failure) => return Ok(Err(fail(failure, completed, *log.borrow_mut())?)),
        };
        if let Err(error) = super::archive::publish_plate(
            (gate.directory, None, *log.borrow_mut()),
            (plate.id, &plate.processed.gcode, &plate.report),
            (gate.no_check, gate.strict),
        ) {
            return Ok(Err(gate.fail(
                error,
                (plate.id, plate.report, completed),
                *log.borrow_mut(),
            )?));
        }
        crate::slice_cache::export(
            slice_options.export_slicedata,
            plate.id,
            slice_options.report,
            &plate.report,
            slice_options.tab_slicedata,
        )?;
        completed.push((plate.id, plate.report.clone()));
        slice_options.pipe.plate_finished();
        plates.push(plate);
    }
    flush_fallbacks(
        std::mem::take(&mut *fallbacks.borrow_mut()),
        *log.borrow_mut(),
    );
    if let Some(plate) = plates.first() {
        *sliced_plate = plate.report.clone();
    }
    Ok(ares_core::export_arranged_sliced_3mf(
        (plates, input_count),
        slice_options.catalog,
        slice_options.model_metadata,
        (
            slice_options.min_save,
            placement == ares_core::Placement::Arrange,
        ),
    ))
}
