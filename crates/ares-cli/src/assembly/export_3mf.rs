//! `--load-assemble-list --export-3mf` packaging
//! (`OrcaSlicer.cpp:823-1097,5375-5606,6389,7340-7405`, `bbs_3mf.cpp:6418`).

use std::{fs, path::Path};

use ares_core::{
    AssembleExportRequest, Assembly, LoadSettingsSliceRequest, Placement, SlicedPlate,
    SlicerContext, export_assembly_3mf,
};

use crate::{
    CliFailure, SliceArgs,
    diagnostics::DiagnosticLog,
    preset_sources::{as_load_settings_files, read_preset_list, sources_for_slice},
};

pub(super) struct ListExportOptions<'a> {
    pub(super) output: &'a Path,
    pub(super) outputdir: Option<&'a Path>,
    pub(super) report: &'a Path,
    pub(super) selection: Option<i32>,
    pub(super) min_save: bool,
    pub(super) no_check: bool,
    pub(super) allow_mix_temp: bool,
    pub(super) mtcpp: i32,
    pub(super) model_metadata: &'a [(String, String)],
    #[cfg(target_os = "linux")]
    pub(super) strict_mode: bool,
}

pub(super) fn run(
    assembly: &Assembly<'_>,
    args: &SliceArgs,
    options: ListExportOptions<'_>,
    diagnostics: &mut DiagnosticLog,
) -> Result<(), CliFailure> {
    let destination = match options.outputdir {
        Some(dir) if !dir.as_os_str().is_empty() && !options.output.is_absolute() => {
            dir.join(options.output)
        }
        _ => options.output.to_path_buf(),
    };
    let settings_files = read_preset_list(args.load_settings.as_deref())?;
    let filament_files = read_preset_list(args.load_filaments.as_deref())?;
    let settings = as_load_settings_files(&settings_files);
    let filaments = as_load_settings_files(&filament_files);
    let loaded_sources = if !settings.is_empty() || !filaments.is_empty() {
        Some(sources_for_slice(
            args.datadir.as_deref(),
            (&settings, &filaments),
            Some(diagnostics),
            options.report,
            #[cfg(target_os = "linux")]
            0,
        )?)
    } else {
        None
    };
    let catalog = if options.selection.is_some() {
        let resources = crate::installed_resources::resolve(None)?;
        crate::project_presets::sliced_export_catalog(&resources, args.datadir.as_deref(), None)?
    } else {
        None
    };
    let mut sliced_plate = SlicedPlate::default();
    let mut completed: Vec<(u32, SlicedPlate)> = Vec::new();
    let context = SlicerContext::new(0)
        .with_no_check(options.no_check)
        .with_cli_path_conflict_check()
        .with_allow_mix_temp(options.allow_mix_temp)
        .with_max_triangle_count(options.mtcpp);
    let archive = export_assembly_3mf(
        assembly,
        (
            LoadSettingsSliceRequest {
                filename: "Assembly",
                settings: &settings,
                filaments: &filaments,
                catalog_json: None,
                loaded_sources: loaded_sources.as_ref(),
                uptodate: false,
                plate: None,
                overrides: &args.print_overrides,
                placement: Placement::None,
                orient: false,
                sliced_plate: &mut sliced_plate,
            },
            AssembleExportRequest {
                selection: options.selection,
                single_3mf_input: false,
                arranged: false,
                is_list: true,
                saved_project: false,
                mixed_saved_project: false,
                min_save: options.min_save,
                uptodate: false,
                catalog: catalog.as_ref(),
                model_metadata: options.model_metadata,
                overrides: &args.print_overrides,
                archive_assets: None,
            },
        ),
        context,
        &mut completed,
        |_plate_id, _gcode, _plate| Ok(()),
    )
    .map_err(|error| {
        CliFailure::project_export_with_destination(
            options.report,
            &destination,
            false,
            format!("Failed exporting 3mf files. {error}"),
        )
    })?;
    if let Some(parent) = destination
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
    {
        let _ = fs::create_dir_all(parent);
    }
    if fs::write(&destination, &archive).is_err() {
        return Err(CliFailure::project_export_with_destination(
            options.report,
            &destination,
            false,
            format!("Failed exporting 3mf files to {}", destination.display()),
        ));
    }
    if options.selection.is_none() {
        #[cfg(target_os = "linux")]
        crate::result_json::write_action_result(
            options.report,
            (0, "Success."),
            (0, options.strict_mode),
            &[],
            &[],
        );
    }
    Ok(())
}
