use std::path::Path;

use crate::{
    args::DirectSliceArgs,
    direct_stl::{arrange::DirectArrangeArgs, clone_objects, skip_objects},
    failure::CliFailure,
};
use ares_core::{
    CliSavedProjectTransform, ConfigOverrides, GenerationMetadata, ImportedStl,
    LoadSettingsRequest, LoadSettingsSliceRequest, SlicedPlate, SlicerContext,
};

pub(super) fn import_models(
    inputs: Vec<(Vec<u8>, &str)>,
    convert: bool,
    transforms: &[CliSavedProjectTransform],
    obj: bool,
) -> Result<Vec<ImportedStl>, ares_core::SliceError> {
    let mut models: Vec<ImportedStl> = inputs
        .into_iter()
        .map(|(bytes, name)| {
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
            Ok(model.with_cli_source_offset(source_offset))
        })
        .collect::<Result<_, ares_core::SliceError>>()?;
    let transforms: Vec<_> = transforms
        .iter()
        .copied()
        .filter(|transform| !matches!(transform, CliSavedProjectTransform::ConvertUnit))
        .collect();
    crate::direct_stl::ground::apply_ordered(&mut models, &transforms)?;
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
            Ok(model
                .with_cli_ensure_on_bed(ensure_on_bed)
                .with_cli_skip_fresh_stl(skip)
                .with_cli_clone_count(clones))
        })
        .collect()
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
    (min_save, catalog, model_metadata): (
        bool,
        Option<&ares_core::PresetCatalogHandle>,
        &[(String, String)],
    ),
) -> Result<Vec<u8>, ares_core::SliceError> {
    if repair {
        for model in &mut models {
            model.repair_volume()?;
        }
    }
    if let Some(selection) = selection
        && selection < 0
    {
        log.invalid_plate_selection(selection, models.len());
        return Err(ares_core::SliceError::InvalidPlateSelection {
            selection,
            total: models.len(),
        });
    }
    let inputs = models.len();
    let several = inputs > 1 || models.iter().any(|model| model.cli_clone_count() > 1);
    if selection.is_none_or(|plate| plate > 1) && several {
        return ares_core::export_imported_stl_models_3mf(
            &models,
            (presets, overrides),
            (placement, orient, uptodate),
            (
                arrange.allow_rotations,
                arrange.align_to_y_axis,
                arrange.avoid_extrusion_cali_region,
                arrange.allow_multicolor_oneplate,
            ),
            (min_save, model_metadata),
        );
    }
    let ([model], false) = (models.as_slice(), several) else {
        let plates = ares_core::slice_stl_models_with_load_settings(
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
            SlicerContext::new(0)
                .with_validation_warning(&mut |warning| {
                    log.warning(format_args!("got warnings: {}", warning.message));
                })
                .with_cli_arrange_mode(arrange.core_mode())
                .with_cli_arrange_rotations(arrange.allow_rotations)
                .with_cli_allow_multicolor_oneplate(arrange.allow_multicolor_oneplate)
                .with_cli_align_to_y_axis(arrange.align_to_y_axis)
                .with_tree_support_diagnostic(&crate::diagnostics::tree_support_diagnostic),
            false,
        )
        .map_err(|failure| *failure.error)?
        .map(|plate| plate.map_err(|failure| *failure.error))
        .collect::<Result<Vec<_>, _>>()?;
        for plate in &plates {
            if let Some(template) = loose_gcode {
                write_plate_gcode(template, plate, log)?;
            }
            completed.push((plate.id, plate.report.clone()));
        }
        if let Some(plate) = plates.first() {
            *sliced_plate = plate.report.clone();
        }
        return ares_core::export_arranged_sliced_3mf(
            (plates, inputs),
            catalog,
            model_metadata,
            min_save,
        );
    };
    if selection.is_none_or(|plate| plate > 1) {
        return ares_core::export_imported_stl_3mf_with_arrange_options(
            model,
            (presets, overrides),
            (placement, orient, uptodate),
            (
                arrange.allow_rotations,
                arrange.align_to_y_axis,
                arrange.avoid_extrusion_cali_region,
                arrange.allow_multicolor_oneplate,
            ),
            min_save,
        );
    }
    let processed = ares_core::slice_stl_with_load_settings_for_export(
        model,
        stl_slice_request(
            filename,
            presets,
            (placement, orient),
            sliced_plate,
            overrides,
        ),
        GenerationMetadata::default(),
        SlicerContext::new(0)
            .with_validation_warning(&mut |warning| {
                log.warning(format_args!("got warnings: {}", warning.message));
            })
            .with_cli_arrange_mode(arrange.core_mode())
            .with_cli_arrange_rotations(arrange.allow_rotations)
            .with_cli_allow_multicolor_oneplate(arrange.allow_multicolor_oneplate)
            .with_cli_align_to_y_axis(arrange.align_to_y_axis)
            .with_tree_support_diagnostic(&crate::diagnostics::tree_support_diagnostic),
    )
    .await?;
    let arrange_disabled = placement == ares_core::Placement::None;
    if let Some(path) = loose_gcode
        && let Err(error) = crate::gcode_file_sink::write_loose_gcode(
            None,
            path,
            &processed.gcode,
            sliced_plate,
            log,
        )
    {
        log.project_slice_error(None, 1, &error);
        return Err(error);
    }
    let first_object_id = ares_core::print_object_id(1, 1, false, !arrange_disabled);
    ares_core::export_sliced_3mf(
        &[],
        filename,
        processed,
        first_object_id,
        (min_save, catalog, model_metadata),
    )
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
