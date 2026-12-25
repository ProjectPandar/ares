use std::path::Path;

use ares_core::{
    CliInspectOptions, CliPresetProject, SavedStlExportOptions, SliceError, StlExport,
};

use crate::{
    CliFailure,
    preset_sources::{ExportPresets, as_load_settings_files},
};

use super::validate::ExportRequest;

pub(super) struct SavedExportOutcome {
    pub(super) exported: Result<Vec<StlExport>, SliceError>,
    pub(super) upward: Option<Vec<String>>,
}

pub(super) fn export_saved(
    (input, input_path): (&[u8], &str),
    preloaded: Option<CliPresetProject>,
    loaded: Option<&ExportPresets>,
    args: &mut ExportRequest<'_>,
    report_path: &Path,
) -> Result<SavedExportOutcome, CliFailure> {
    let marked = ares_core::saved_project_is_bbl_family(input);
    let options = SavedStlExportOptions {
        convert_unit: args.convert_unit,
        transforms: args.transforms,
        repair: args.repair,
        orient: args.orient,
        arrange: args.arrange.forced() || (!args.arrange.disabled() && !marked),
        allow_rotations: args.arrange_options.0,
        allow_multicolor_oneplate: args.allow_multicolor_oneplate,
        enable_timelapse: args.enable_timelapse,
        ensure_on_bed: args.ensure_on_bed,
    };
    if let Some(project) = preloaded {
        let settings = loaded
            .map(|presets| as_load_settings_files(&presets.settings))
            .unwrap_or_default();
        let filaments = loaded
            .map(|presets| as_load_settings_files(&presets.filaments))
            .unwrap_or_default();
        let presets = ares_core::LoadSettingsRequest {
            settings: &settings,
            filaments: &filaments,
            loaded_sources: loaded.map(|presets| &presets.sources),
            overrides: &args.overrides,
        };
        let refresh_args = crate::native_refresh::SavedProjectRefresh {
            datadir: args.datadir,
            report: report_path,
            uptodate: args.uptodate,
            uptodate_settings: args.uptodate_settings,
            uptodate_filaments: args.uptodate_filaments,
            enable_timelapse: args.enable_timelapse,
            skip_modified_gcodes: args.skip_modified_gcodes,
        };
        args.diagnostics.startup_version();
        let (refreshed, upward) = crate::native_refresh::refresh_saved_project(
            project,
            &presets,
            &refresh_args,
            args.diagnostics,
        )?;
        let exported =
            ares_core::export_saved_stl_project_from_project(refreshed, input_path, options);
        return Ok(SavedExportOutcome {
            exported,
            upward: Some(upward),
        });
    }
    let exported = if let Some(loaded) = loaded {
        let settings = as_load_settings_files(&loaded.settings);
        let filaments = as_load_settings_files(&loaded.filaments);
        let presets = loaded.request(&settings, &filaments, &args.overrides);
        ares_core::export_saved_stl_project(input, Some(&presets), input_path, options)
    } else {
        ares_core::export_saved_stl_project(input, None, input_path, options)
    };
    Ok(SavedExportOutcome {
        exported,
        upward: None,
    })
}

pub(super) fn export_transformed_inputs(
    inputs: &[(&[u8], &str)],
    input_path: &str,
    loaded: Option<&ExportPresets>,
    args: &ExportRequest<'_>,
) -> Result<Vec<StlExport>, SliceError> {
    let settings = loaded
        .map(|presets| as_load_settings_files(&presets.settings))
        .unwrap_or_default();
    let filaments = loaded
        .map(|presets| as_load_settings_files(&presets.filaments))
        .unwrap_or_default();
    let options = CliInspectOptions {
        loaded_sources: loaded.map(|presets| &presets.sources),
        transforms: args.transforms,
        arrange: Some(args.arrange),
        allow_rotations: args.arrange_options.0,
        align_to_y_axis: args.arrange_options.1,
        orient: args.orient,
        ensure_on_bed: args.ensure_on_bed,
        repair: args.repair,
        enable_timelapse: args.enable_timelapse,
        saved_refreshed: false,
        preloaded: None,
    };
    let project = ares_core::load_cli_inspect_project_with_options(
        inputs,
        &settings,
        &filaments,
        &args.overrides,
        options,
    )?;
    ares_core::export_project_stls(&project, input_path)
}
