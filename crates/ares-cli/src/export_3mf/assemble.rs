//! CLI `--assemble --export-3mf` route (`OrcaSlicer.cpp:4911-4936,7340-7405`,
//! `bbs_3mf.cpp:8585-8601`).

use std::path::Path;

use ares_core::{CliAssembleExportRequest, SlicedPlate, SlicerContext, export_cli_assemble_3mf};

use crate::{
    CliFailure,
    args::DirectSliceArgs,
    preset_sources::{ExportPresets, as_load_settings_files, take_cli_config_overrides},
};

use super::{archive, model, options, preflight};

pub(super) async fn run_direct(
    args: &mut DirectSliceArgs,
    output: &Path,
    warnings: &mut crate::PositionalWarnings,
    admission: &mut crate::first_3mf::Admission,
    pipe: &crate::progress_pipe::ProgressPipe,
) -> Result<(), CliFailure> {
    crate::settings_export::reject_export_stdout_conflicts(args, output)?;
    args.diagnostics.startup_version();
    let version_report = model::version_report(args);
    let input_paths = args.inputs.clone();
    let models = preflight::admitted_models(&input_paths, output, admission)?;
    crate::preset_sources::apply_default_filament(
        &mut args.load_filaments,
        args.load_defaultfila,
        &version_report,
    )?;
    let sliced = args.selection.is_some();
    if let [(input, filename)] = models.as_slice()
        && !sliced
        && Path::new(filename)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
    {
        crate::check_positional_project_version(input, args.allow_newer_file, &version_report)?;
    }
    let mut ctx = crate::preset_sources::PresetReadContext::new(
        &version_report,
        Some(&mut args.diagnostics),
        Some(&mut *warnings),
    );
    let files = ExportPresets::load(
        args.datadir.as_deref(),
        args.load_settings.as_deref().unwrap_or_default(),
        args.load_filaments.as_deref().unwrap_or_default(),
        &mut ctx,
    )?;
    let overrides = take_cli_config_overrides(args)?;
    let settings = as_load_settings_files(&files.settings);
    let filaments = as_load_settings_files(&files.filaments);
    let inputs: Vec<(&[u8], &str)> = models
        .iter()
        .map(|(bytes, name)| (bytes.as_slice(), *name))
        .collect();
    let mut upward_report = Vec::new();
    let saved_project_doc = inputs.first().and_then(|(bytes, name)| {
        Path::new(name)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
            .then(|| ares_core::is_saved_project_input(bytes, name))
            .filter(|&saved| saved)
            .and_then(|_| ares_core::CliUnsliced3mf::admit(bytes, name).ok())
    });
    let upward_source = saved_project_doc
        .as_ref()
        .and_then(|project| project.upward_source().ok())
        .flatten();
    if let Some(source) = upward_source {
        upward_report = crate::compatible_machine::export_upward(Some(source), None)?;
    }
    let catalog = if sliced || upward_source.is_some() {
        let resources = crate::installed_resources::resolve(None)?;
        crate::project_presets::sliced_export_catalog(
            &resources,
            args.datadir.as_deref(),
            upward_source,
        )?
    } else {
        None
    };
    let metadata = args.model_metadata();
    let mut completed: Vec<(u32, SlicedPlate)> = Vec::new();
    let context = SlicerContext::new(0)
        .with_no_check(args.slice_no_check())
        .with_allow_mix_temp(args.allow_mix_temp)
        .with_max_triangle_count(args.mtcpp.unwrap_or_default());
    let archive = export_cli_assemble_3mf(
        CliAssembleExportRequest {
            inputs: &inputs,
            loaded_sources: (!files.settings.is_empty() || !files.filaments.is_empty())
                .then_some(&files.sources),
            preset_settings: &settings,
            preset_filaments: &filaments,
            catalog: catalog.as_ref(),
            overrides: &overrides,
            transforms: args.saved_transform.ordered(),
            arrange: args.arrange.core_mode(),
            allow_rotations: args.arrange.allow_rotations,
            align_to_y_axis: args.arrange.align_to_y_axis,
            orient: args.effective_orient(),
            ensure_on_bed: args.ensure_on_bed == Some(true),
            repair: args.repair == Some(true),
            selection: args.selection,
            min_save: args.min_save,
            uptodate: args.uptodate,
            model_metadata: &metadata,
            load_filament_ids: &args.load_filament_ids,
        },
        context,
        &mut completed,
        |plate_id, gcode, plate| {
            if let Some(directory) = args.outputdir.as_deref() {
                let path = directory.join(format!("plate_{plate_id}.gcode"));
                crate::gcode_file_sink::write_loose_gcode(
                    None,
                    &path,
                    gcode,
                    (plate_id, plate),
                    &mut args.diagnostics,
                )?;
            }
            Ok(())
        },
    )
    .map_err(|error| {
        CliFailure::project_export(
            output,
            false,
            format!("Failed exporting 3mf files. {error}"),
        )
        .with_upward_report(std::mem::take(&mut upward_report))
    })?;
    pipe.export_milestones();
    if !archive::publish(output, &archive, &mut args.diagnostics) {
        return Err(
            archive::failure(output, &version_report, completed).with_upward_report(upward_report)
        );
    }
    #[cfg(target_os = "linux")]
    {
        let sliced_plate = completed
            .last()
            .map(|(_, plate)| plate.clone())
            .unwrap_or_default();
        model::finish_success(
            args,
            &version_report,
            warnings,
            (false, !sliced, false, false, !sliced),
            options::ExportSuccessReports {
                upward: &upward_report,
                downward: &[],
                sliced_plate,
                completed: &completed,
            },
        );
    }
    Ok(())
}
