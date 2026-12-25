use ares_core::{ConfigOverrides, SavedStlExportOptions};

use std::path::Path;
use std::sync::Arc;

use crate::{
    CliFailure, SliceArgs,
    args::DirectSliceArgs,
    preset_sources::{ExportPresets, as_load_settings_files, borrow_preset_labels},
};

use super::validate::{ExportRequest, reject_unloadable_inputs};

pub(super) fn export_raw_transformed<'a>(
    inputs_paths: Vec<(&'a [u8], &'a str, &'a str)>,
    args: &super::validate::ExportRequest<'_>,
    transforms: &[ares_core::CliSavedProjectTransform],
) -> Result<Vec<ares_core::StlExport>, ares_core::SliceError> {
    let overrides = ConfigOverrides::default();
    let presets = ares_core::LoadSettingsRequest {
        loaded_sources: None,
        settings: &[],
        filaments: &[],
        overrides: &overrides,
    };
    ares_core::export_stls_arranged_cli_with_source_paths(
        inputs_paths,
        presets,
        ares_core::StlArrangeOptions {
            orient: args.orient,
            repair: args.repair,
            allow_rotations: args.arrange_options.0,
            align_to_y_axis: args.arrange_options.1,
        },
        (args.arrange, &args.clone_objects, &args.load_filament_ids),
        transforms,
    )
}

pub(super) fn saved_project_artifacts(
    args: &ExportRequest<'_>,
    loaded: Option<&ExportPresets>,
    preloaded: Option<ares_core::CliPresetProject>,
    (input, input_path): (&[u8], &str),
    options: SavedStlExportOptions,
) -> Result<Result<Vec<ares_core::StlExport>, ares_core::SliceError>, CliFailure> {
    let report_path = args.outputdir.join("result.stl");
    if let Some(loaded) = loaded {
        let settings = as_load_settings_files(&loaded.settings);
        let filaments = as_load_settings_files(&loaded.filaments);
        let presets = loaded.request(&settings, &filaments, &args.overrides);
        Ok(ares_core::export_saved_stl_project(
            input,
            Some(&presets),
            input_path,
            options,
            &args.transforms,
        ))
    } else if let Some(project) = preloaded {
        let source = project.upward_source().map_err(|error| {
            crate::failure::slice_error_to_failure(
                error,
                &report_path,
                #[cfg(target_os = "linux")]
                0,
            )
        })?;
        let resources = crate::installed_resources::resolve(None)?;
        let catalog =
            crate::project_presets::load_system_catalog(&resources, args.datadir, source)?;
        let request = ares_core::LoadSettingsRequest {
            settings: &[],
            filaments: &[],
            loaded_sources: None,
            overrides: &args.overrides,
        };
        let project = project
            .into_refreshed_project(&request, None, Some(&catalog))
            .map_err(|error| {
                crate::failure::slice_error_to_failure(
                    error,
                    &report_path,
                    #[cfg(target_os = "linux")]
                    0,
                )
            })?;
        Ok(ares_core::export_saved_stl_project_from_project(
            project,
            input_path,
            options,
            &args.transforms,
        ))
    } else {
        Ok(ares_core::export_saved_stl_project(
            input,
            None,
            input_path,
            options,
            &args.transforms,
        ))
    }
}

pub(super) fn saved_project_bytes<'a>(files: &'a [(Arc<Vec<u8>>, &'a str)]) -> &'a [u8] {
    let (input, _) = files
        .iter()
        .find(|(bytes, filename)| ares_core::is_saved_project_input(bytes, filename))
        .expect("saved project input");
    input
}

pub(crate) fn requested(args: &SliceArgs) -> bool {
    args.export_stl.is_some() || args.export_stls.is_some() || args.repair.is_some()
}

pub(crate) fn run_direct_with_report(
    args: &mut DirectSliceArgs,
    write_report: bool,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    let outputdir = args.outputdir.as_deref().unwrap_or_else(|| Path::new("."));
    let clone_objects = args.clone_objects.clone();
    let load_filament_ids = args.load_filament_ids.clone();
    reject_unloadable_inputs(&args.inputs, outputdir)?;
    // OrcaSlicer.cpp:1545,5051-5066: only an explicit --arrange 0 disables
    // the default arrange; omitted/auto values keep it armed. The
    // singular and plural actions share the pipeline (`:6398-6412`), so
    // the arranged route also serves plural STL, 3MF, OBJ and AMF inputs.
    let all_stl = args.inputs.iter().all(|input| {
        input
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("stl") || ext.eq_ignore_ascii_case("oltp"))
    });
    let technology =
        crate::failure::technology_without_presets(args, &outputdir.join("result.stl"));
    let overrides = args.print_overrides.clone();
    let strict_mode = args.strict_enabled();
    super::export(
        ExportRequest {
            diagnostics: &mut args.diagnostics,
            inputs: &args.inputs,
            outputdir,
            export_stls: args.export_stls.as_deref(),
            datadir: args.datadir.as_deref(),
            repair: args.repair == Some(true),
            convert_unit: args.convert_unit,
            orient: args.orient == Some(1),
            arrange: args.arrange.core_mode(),
            arrange_options: (args.arrange.allow_rotations, args.arrange.align_to_y_axis),
            allow_multicolor_oneplate: args.arrange.allow_multicolor_oneplate,
            transforms: args.saved_transform.ordered().to_vec(),
            clone_objects,
            load_filament_ids,
            allow_newer_file: args.allow_newer_file,
            load_settings: args
                .load_settings
                .as_deref()
                .map(borrow_preset_labels)
                .unwrap_or_default(),
            load_filaments: borrow_preset_labels(
                args.load_filaments.as_deref().unwrap_or_default(),
            ),
            technology,
            overrides,
            adopt_stl: all_stl,
            write_report,
            strict_mode,
        },
        admission,
    )
}
