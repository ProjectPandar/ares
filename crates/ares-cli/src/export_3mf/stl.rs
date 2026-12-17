use std::path::Path;

use crate::{args::DirectSliceArgs, direct_stl::arrange::DirectArrangeArgs};
use ares_core::{
    CliSavedProjectTransform, ConfigOverrides, GenerationMetadata, ImportedStl,
    LoadSettingsRequest, LoadSettingsSliceRequest, SlicedPlate, SlicerContext,
};

pub(super) fn import_models(
    inputs: Vec<(Vec<u8>, &str)>,
    convert: bool,
    transforms: &[CliSavedProjectTransform],
) -> Result<Vec<ImportedStl>, ares_core::SliceError> {
    inputs
        .into_iter()
        .map(|(bytes, name)| {
            let mut model = ImportedStl::read(&bytes, name)
                .map_err(|error| ares_core::SliceError::ModelRead(Box::new(error)))?;
            let source_offset = model.source_offset();
            if convert && let Some(unit) = model.infer_unit() {
                model.convert_to_millimeters(unit);
            }
            for &transform in transforms {
                model.apply_cli_transform(transform)?;
            }
            Ok(model.with_cli_source_offset(source_offset))
        })
        .collect()
}

pub(super) async fn export_stl(
    (filename, models): (&str, Vec<ImportedStl>),
    (presets, overrides): (LoadSettingsRequest<'_>, &ConfigOverrides),
    (selection, placement, orient, arrange, uptodate): (
        Option<i32>,
        ares_core::Placement,
        bool,
        &DirectArrangeArgs,
        bool,
    ),
    (sliced_plate, loose_gcode, log): (
        &mut SlicedPlate,
        Option<&Path>,
        &mut crate::diagnostics::DiagnosticLog,
    ),
    (min_save, catalog, model_metadata): (
        bool,
        Option<&ares_core::PresetCatalogHandle>,
        &[(String, String)],
    ),
) -> Result<Vec<u8>, ares_core::SliceError> {
    if let Some(selection) = selection
        && selection < 0
    {
        log.invalid_plate_selection(selection, models.len());
        return Err(ares_core::SliceError::InvalidPlateSelection {
            selection,
            total: models.len(),
        });
    }
    let [model] = models.as_slice() else {
        let plates = ares_core::slice_stl_models_with_load_settings(
            models,
            stl_slice_request(
                filename,
                presets,
                placement,
                &mut SlicedPlate::default(),
                &ConfigOverrides::default(),
            ),
            (None, 0),
            SlicerContext::new(0),
            false,
        )
        .map_err(|failure| *failure.error)?
        .map(|plate| plate.map_err(|failure| *failure.error))
        .collect::<Result<Vec<_>, _>>()?;
        return ares_core::export_arranged_sliced_3mf(plates, catalog, model_metadata);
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
        );
    }
    let processed = ares_core::slice_stl_with_load_settings_for_export(
        model,
        stl_slice_request(
            filename,
            presets,
            placement,
            sliced_plate,
            &ConfigOverrides::default(),
        ),
        GenerationMetadata::default(),
        SlicerContext::new(0),
    )
    .await?;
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
    ares_core::export_sliced_3mf(
        &[],
        filename,
        processed,
        ares_core::print_object_id(1, 1, false),
        (min_save, catalog, model_metadata),
    )
}

pub(super) fn loose_gcode(args: &DirectSliceArgs, publish: bool) -> Option<std::path::PathBuf> {
    args.outputdir
        .as_deref()
        .filter(|_| publish)
        .map(|dir| dir.join("plate_1.gcode"))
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
    placement: ares_core::Placement,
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
        orient: false,
        sliced_plate,
    }
}
