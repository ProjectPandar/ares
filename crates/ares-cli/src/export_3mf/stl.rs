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
    LoadSettingsRequest, LoadSettingsSliceRequest, SliceError, SlicedPlate, SlicerContext,
};

/// The options that `print->process()` and `export_gcode()` read for each plate.
pub(super) struct PlateGate<'a> {
    pub(super) directory: Option<&'a Path>,
    pub(super) report: &'a Path,
    pub(super) no_check: bool,
    pub(super) strict: bool,
    pub(super) allow_mix_temp: bool,
}

impl PlateGate<'_> {
    fn fail(
        &self,
        error: SliceError,
        (plate, report, completed): (u32, SlicedPlate, &mut Vec<(u32, SlicedPlate)>),
        log: &mut crate::diagnostics::DiagnosticLog,
    ) -> Result<SliceError, CliFailure> {
        if !is_plate_error(&error) {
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
    (sliced_plate, completed, gate, log): (
        &mut SlicedPlate,
        &mut Vec<(u32, SlicedPlate)>,
        PlateGate<'_>,
        &mut crate::diagnostics::DiagnosticLog,
    ),
    (min_save, catalog, model_metadata): (
        bool,
        Option<&ares_core::PresetCatalogHandle>,
        &[(String, String)],
    ),
) -> Result<Result<Vec<u8>, SliceError>, CliFailure> {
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
        return Ok(Err(SliceError::InvalidPlateSelection {
            selection,
            total: models.len(),
        }));
    }
    let inputs = models.len();
    let several = inputs > 1 || models.iter().any(|model| model.cli_clone_count() > 1);
    if selection.is_none_or(|plate| plate > 1) && several {
        return Ok(ares_core::export_imported_stl_models_3mf(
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
        ));
    }
    let context = SlicerContext::new(0)
        .with_no_check(gate.no_check)
        .with_allow_mix_temp(gate.allow_mix_temp)
        .with_cli_path_conflict_check()
        .with_cli_warning_admission(gate.strict)
        .with_cli_arrange_mode(arrange.core_mode())
        .with_cli_arrange_rotations(arrange.allow_rotations)
        .with_cli_allow_multicolor_oneplate(arrange.allow_multicolor_oneplate)
        .with_cli_align_to_y_axis(arrange.align_to_y_axis)
        .with_tree_support_diagnostic(&crate::diagnostics::tree_support_diagnostic);
    let ([model], false) = (models.as_slice(), several) else {
        let log = std::cell::RefCell::new(log);
        let mut log_warning = |warning: &ares_core::ValidationWarning| {
            log.borrow_mut()
                .warning(format_args!("got warnings: {}", warning.message));
        };
        let sliced = ares_core::slice_stl_models_with_load_settings(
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
            context.with_validation_warning(&mut log_warning),
            false,
        );
        let fail = |failure: ares_core::StlPlateFailure,
                    completed: &mut Vec<(u32, SlicedPlate)>,
                    log: &mut crate::diagnostics::DiagnosticLog| {
            let report = failure.report.map(|report| *report).unwrap_or_default();
            gate.fail(*failure.error, (failure.plate, report, completed), log)
        };
        let sliced = match sliced {
            Ok(sliced) => sliced,
            Err(failure) => return Ok(Err(fail(failure, completed, *log.borrow_mut())?)),
        };
        let mut plates = Vec::new();
        for plate in sliced {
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
            completed.push((plate.id, plate.report.clone()));
            plates.push(plate);
        }
        if let Some(plate) = plates.first() {
            *sliced_plate = plate.report.clone();
        }
        return Ok(ares_core::export_arranged_sliced_3mf(
            (plates, inputs),
            catalog,
            model_metadata,
            min_save,
        ));
    };
    if selection.is_none_or(|plate| plate > 1) {
        return Ok(ares_core::export_imported_stl_3mf_with_arrange_options(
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
        ));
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
        context.with_validation_warning(&mut |warning| {
            log.warning(format_args!("got warnings: {}", warning.message));
        }),
    )
    .await
    .and_then(|processed| {
        super::archive::publish_plate(
            (gate.directory, None, log),
            (1, &processed.gcode, sliced_plate),
            (gate.no_check, gate.strict),
        )?;
        Ok(processed)
    });
    let processed = match processed {
        Ok(processed) => processed,
        Err(error) => {
            let report = std::mem::take(sliced_plate);
            return Ok(Err(gate.fail(error, (1, report, completed), log)?));
        }
    };
    let first_object_id =
        ares_core::print_object_id(1, 1, false, placement != ares_core::Placement::None);
    Ok(ares_core::export_sliced_3mf(
        &[],
        filename,
        processed,
        first_object_id,
        (min_save, catalog, model_metadata),
    ))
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
