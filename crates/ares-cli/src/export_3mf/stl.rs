use std::path::Path;

use crate::{CliFailure, args::DirectSliceArgs, direct_stl::arrange::DirectArrangeArgs};
use ares_core::{
    CliSavedProjectTransform, ConfigOverrides, GenerationMetadata, ImportedStl,
    LoadSettingsRequest, LoadSettingsSliceRequest, SlicedPlate, SlicerContext,
};

use super::options::ExportSliceOptions;

pub(super) fn import_models(
    inputs: Vec<(std::sync::Arc<Vec<u8>>, &str)>,
    convert: bool,
    transforms: &[CliSavedProjectTransform],
    obj: bool,
    (clones, filament_ids): (&[i32], &[i32]),
) -> Result<Vec<ImportedStl>, ares_core::SliceError> {
    let mut models: Vec<ImportedStl> = inputs
        .into_iter()
        .enumerate()
        .map(|(index, (bytes, name))| {
            let mut model = if obj {
                ImportedStl::from_obj(&bytes, name)?
            } else {
                ImportedStl::read(&bytes, name)
                    .map_err(|error| ares_core::SliceError::ModelRead(Box::new(error)))?
            };
            let source_offset = model.source_offset();
            if convert && let Some(unit) = model.infer_unit() {
                model.convert_to_millimeters(unit);
            }
            let mut model = model.with_cli_source_offset(source_offset);
            if let Some(slot) = filament_ids.get(index).copied().filter(|&id| id > 0) {
                model = model.with_cli_filament_slot(Some(slot));
            }
            if let Some(count) = clones.get(index).copied().filter(|&count| count > 1) {
                model = model.with_cli_clone_count(count as u16);
            }
            Ok(model)
        })
        .collect::<Result<_, ares_core::SliceError>>()?;
    crate::direct_stl::ground::apply_ordered(&mut models, transforms)?;
    Ok(models)
}

pub(super) async fn export_stl(
    (filename, mut models, repair): (&str, Vec<ImportedStl>, bool),
    (presets, overrides): (LoadSettingsRequest<'_>, &ConfigOverrides),
    (selection, placement, orient, arrange, uptodate): (
        Option<i32>,
        ares_core::Placement,
        bool,
        &DirectArrangeArgs,
        bool,
    ),
    (sliced_plate, completed, loose_gcode, log): (
        &mut SlicedPlate,
        &mut Vec<(u32, SlicedPlate)>,
        Option<&Path>,
        &mut crate::diagnostics::DiagnosticLog,
    ),
    slice_options: ExportSliceOptions<'_>,
) -> Result<Result<Vec<u8>, ares_core::SliceError>, CliFailure> {
    let min_save = slice_options.min_save;
    let catalog = slice_options.catalog;
    let model_metadata = slice_options.model_metadata;
    let custom_gcodes = crate::custom_gcodes::read(
        slice_options.actions.load_custom_gcodes.as_deref(),
        slice_options.report,
        slice_options.actions.skip_modified_gcodes,
    )?;
    crate::downward::reject_stl_targets(slice_options.actions, slice_options.report)?;
    if repair {
        for model in &mut models {
            if let Err(error) = model.repair_volume() {
                return Ok(Err(error));
            }
        }
    }
    if let Some(selection) = selection
        && selection < 0
    {
        log.invalid_plate_selection(selection, models.len());
        return Ok(Err(ares_core::SliceError::InvalidPlateSelection {
            selection,
            total: models.len(),
        }));
    }
    let expand = models.len() != 1 || models[0].cli_clone_count() > 1;
    if selection.is_none_or(|plate| plate > 1) && expand {
        return Ok(
            ares_core::export_imported_stl_models_3mf_with_custom_gcodes(
                &models,
                (presets, overrides),
                (placement, orient, uptodate),
                (
                    arrange.allow_rotations,
                    arrange.align_to_y_axis,
                    arrange.avoid_extrusion_cali_region,
                    arrange.allow_multicolor_oneplate,
                ),
                (min_save, model_metadata, custom_gcodes.as_ref()),
            ),
        );
    }
    let [model] = models.as_slice() else {
        let fallbacks = std::cell::RefCell::new(Vec::new());
        let plates_result = {
            let log_slicedata = |event| fallbacks.borrow_mut().push(event);
            match ares_core::slice_stl_models_with_load_settings(
                models,
                stl_slice_request(
                    filename,
                    presets,
                    (placement, orient),
                    &mut SlicedPlate::default(),
                    overrides,
                ),
                (
                    None,
                    // Negative selection returned above as InvalidPlateSelection.
                    selection.unwrap_or(0) as u32,
                ),
                stl_context(arrange, slice_options, custom_gcodes)
                    .with_cli_slicedata_fallback(&log_slicedata),
                false,
            ) {
                Ok(iter) => iter
                    .map(|plate| plate.map_err(|failure| *failure.error))
                    .collect::<Result<Vec<_>, _>>(),
                Err(failure) => Err(*failure.error),
            }
        };
        flush_fallbacks(fallbacks.into_inner(), log);
        let plates = match plates_result {
            Ok(plates) => plates,
            Err(error) => return Ok(Err(error)),
        };
        for plate in &plates {
            if let Some(template) = loose_gcode
                && let Err(error) = write_plate_gcode(template, plate, log)
            {
                return Ok(Err(error));
            }
            crate::slice_cache::export(
                slice_options.export_slicedata,
                plate.id,
                slice_options.report,
                &plate.report,
                slice_options.tab_slicedata,
            )?;
            completed.push((plate.id, plate.report.clone()));
        }
        if let Some(plate) = plates.first() {
            *sliced_plate = plate.report.clone();
        }
        return Ok(ares_core::export_arranged_sliced_3mf(
            plates,
            catalog,
            model_metadata,
            min_save,
        ));
    };
    if selection.is_none_or(|plate| plate > 1) {
        return Ok(
            ares_core::export_imported_stl_models_3mf_with_custom_gcodes(
                std::slice::from_ref(model),
                (presets, overrides),
                (placement, orient, uptodate),
                (
                    arrange.allow_rotations,
                    arrange.align_to_y_axis,
                    arrange.avoid_extrusion_cali_region,
                    arrange.allow_multicolor_oneplate,
                ),
                (min_save, &[], custom_gcodes.as_ref()),
            ),
        );
    }
    let fallbacks = std::cell::RefCell::new(Vec::new());
    let log_slicedata = |event| fallbacks.borrow_mut().push(event);
    let processed = match ares_core::slice_stl_with_load_settings_for_export(
        model,
        stl_slice_request(
            filename,
            presets,
            (placement, orient),
            sliced_plate,
            overrides,
        ),
        GenerationMetadata::default(),
        stl_context(arrange, slice_options, custom_gcodes)
            .with_cli_slicedata_fallback(&log_slicedata),
    )
    .await
    {
        Ok(processed) => {
            flush_fallbacks(fallbacks.into_inner(), log);
            processed
        }
        Err(error) => {
            flush_fallbacks(fallbacks.into_inner(), log);
            return Ok(Err(error));
        }
    };
    let arrange_disabled = placement == ares_core::Placement::None;
    if let Some(path) = loose_gcode
        && let Err(error) = crate::gcode_file_sink::write_loose_gcode(
            None,
            path,
            &processed.gcode,
            (1, sliced_plate),
            log,
        )
    {
        log.project_slice_error(None, 1, &error);
        return Ok(Err(error));
    }
    crate::slice_cache::export(
        slice_options.export_slicedata,
        1,
        slice_options.report,
        sliced_plate,
        slice_options.tab_slicedata,
    )?;
    let first_object_id = ares_core::print_object_id(1, 1, false, !arrange_disabled);
    Ok(ares_core::export_sliced_3mf(
        &[],
        filename,
        processed,
        first_object_id,
        (min_save, catalog, model_metadata),
    ))
}

pub(super) fn loose_gcode(args: &DirectSliceArgs, publish: bool) -> Option<std::path::PathBuf> {
    args.outputdir
        .as_deref()
        .filter(|_| publish)
        .map(|dir| dir.join("plate_1.gcode"))
}

fn write_plate_gcode(
    template: &Path,
    plate: &ares_core::SlicedStlPlate,
    log: &mut crate::diagnostics::DiagnosticLog,
) -> Result<(), ares_core::SliceError> {
    let path = template.with_file_name(format!("plate_{}.gcode", plate.id));
    match crate::gcode_file_sink::write_gcode(None, &path, &plate.processed.gcode, log) {
        Ok(()) => Ok(()),
        Err(error) => {
            let error = crate::gcode_file_sink::export_error(error, plate.id, &plate.report);
            log.project_slice_error(None, plate.id, &error);
            Err(error)
        }
    }
}

pub(super) fn retained_gcode_failure(
    error: ares_core::SliceError,
    loose_gcode: Option<&Path>,
    version_report: &Path,
) -> crate::CliFailure {
    if let Some(path) = loose_gcode {
        crate::failure::slice_error_to_failure(
            error,
            path,
            #[cfg(target_os = "linux")]
            1,
        )
    } else {
        crate::failure::slicing::retained_without_gcode(&error, version_report)
            .expect("retained G-code failure maps to -102")
    }
}

fn stl_context<'a>(
    arrange: &DirectArrangeArgs,
    slice_options: ExportSliceOptions<'_>,
    custom_gcodes: Option<ares_core::CustomGCodeInfo>,
) -> SlicerContext<'a> {
    let context = SlicerContext::new(0)
        .with_normative_check(slice_options.actions.normative_check)
        .with_skip_modified_gcodes(slice_options.actions.skip_modified_gcodes)
        .with_slicedata_capture(slice_options.export_slicedata.is_some())
        .with_slicedata_load(crate::slice_cache::load_payload(
            slice_options.load_slicedata,
        ))
        .with_cli_arrange_mode(arrange.core_mode())
        .with_cli_arrange_rotations(arrange.allow_rotations)
        .with_cli_allow_multicolor_oneplate(arrange.allow_multicolor_oneplate)
        .with_cli_align_to_y_axis(arrange.align_to_y_axis)
        .with_tree_support_diagnostic(&crate::diagnostics::tree_support_diagnostic);
    match custom_gcodes {
        Some(info) => context.with_custom_gcodes(0, info),
        None => context,
    }
}

fn flush_fallbacks(
    fallbacks: Vec<ares_core::SliceDataFallback>,
    log: &mut crate::diagnostics::DiagnosticLog,
) {
    for event in fallbacks {
        log.slicedata_load_fallback(event);
    }
}

fn stl_slice_request<'a>(
    filename: &'a str,
    presets: LoadSettingsRequest<'a>,
    (placement, orient): (ares_core::Placement, bool),
    sliced_plate: &'a mut SlicedPlate,
    overrides: &'a ConfigOverrides,
) -> LoadSettingsSliceRequest<'a> {
    LoadSettingsSliceRequest {
        filename,
        catalog_json: None,
        loaded_sources: presets.loaded_sources,
        uptodate: false,
        settings: presets.settings,
        filaments: presets.filaments,
        plate: None,
        overrides,
        placement,
        orient,
        sliced_plate,
    }
}
