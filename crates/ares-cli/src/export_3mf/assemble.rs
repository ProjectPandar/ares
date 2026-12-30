//! CLI `--assemble --export-3mf` route (`OrcaSlicer.cpp:4911-4936,7340-7405`,
//! `bbs_3mf.cpp:8585-8601`).

use std::path::Path;

use ares_core::{
    CliAssembleExportRequest, SliceError, SlicedPlate, SlicerContext, export_cli_assemble_3mf,
};

use crate::{
    CliFailure,
    args::DirectSliceArgs,
    preset_sources::{ExportPresets, as_load_settings_files, take_cli_config_overrides},
};

use super::{archive, model, preflight};

pub(super) async fn run_direct(
    args: &mut DirectSliceArgs,
    output: &Path,
    warnings: &mut crate::PositionalWarnings,
    admission: &mut crate::first_3mf::Admission,
    pipe: &crate::progress_pipe::ProgressPipe,
) -> Result<(), CliFailure> {
    let version_report = model::version_report(args);
    crate::settings_export::reject_export_stdout_conflicts(args, &version_report)?;
    args.diagnostics.startup_version();
    let input_paths = args.inputs.clone();
    let models = preflight::admitted_models(&input_paths, &version_report, output, admission)?;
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
        args.datadir.as_deref(),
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
        (crate::input_extension(Path::new(name)).as_deref() == Some("3mf"))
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
    let resources = (sliced || upward_source.is_some() || args.uptodate)
        .then(|| crate::installed_resources::resolve(None))
        .transpose()?;
    let mut refresh_log = std::mem::replace(
        &mut args.diagnostics,
        crate::diagnostics::DiagnosticLog::silent(),
    );
    let refresh = upward_source
        .as_ref()
        .filter(|_| args.uptodate && files.settings.is_empty() && files.filaments.is_empty())
        .map(|source| {
            crate::native_refresh::load_for_project(
                crate::native_refresh::RefreshInputs {
                    datadir: args.datadir.as_deref(),
                    resources_dir: resources.as_deref(),
                    settings: args.uptodate_settings.as_deref(),
                    filaments: args.uptodate_filaments.as_deref(),
                    #[cfg(target_os = "linux")]
                    output: &version_report,
                },
                source,
                Some(&mut refresh_log),
            )
        })
        .transpose()?;
    args.diagnostics = refresh_log;
    let catalog = if refresh.is_none() && (sliced || upward_source.is_some()) {
        let resources = resources
            .as_deref()
            .expect("resources resolved for sliced or saved assemble export");
        crate::project_presets::sliced_export_catalog(
            resources,
            args.datadir.as_deref(),
            upward_source,
        )?
    } else {
        None
    };
    if let Some(source) = upward_source.as_ref() {
        let settings_files = as_load_settings_files(&files.settings);
        let filament_files = as_load_settings_files(&files.filaments);
        args.diagnostics.project_vendors(
            Some(source),
            (&settings_files, &filament_files, Some(&files.sources)),
            (refresh.as_ref(), catalog.as_ref(), args.uptodate),
            resources.as_deref(),
        );
    }
    let metadata = args.model_metadata();
    let mut completed: Vec<(u32, SlicedPlate)> = Vec::new();
    let (no_check, strict) = (args.slice_no_check(), args.strict_enabled());
    let gcode = crate::diagnostics::GcodeRecorder::new(args.outputdir.clone());
    let log_gcode = gcode.callback();
    let context = SlicerContext::new(0)
        .with_no_check(no_check)
        .with_allow_mix_temp(args.allow_mix_temp)
        .with_max_triangle_count(args.mtcpp.unwrap_or_default())
        .with_tree_support_diagnostic(&crate::diagnostics::tree_support_diagnostic)
        .with_gcode_diagnostic(&log_gcode)
        .with_orientation_diagnostic(&crate::orientation::print);
    let archive = export_cli_assemble_3mf(
        CliAssembleExportRequest {
            inputs: &inputs,
            loaded_sources: (!files.settings.is_empty() || !files.filaments.is_empty())
                .then_some(&files.sources),
            preset_settings: &settings,
            preset_filaments: &filaments,
            catalog: catalog.as_ref(),
            refresh: refresh.as_ref(),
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
            archive::publish_plate(
                (args.outputdir.as_deref(), None, &mut args.diagnostics),
                (plate_id, gcode, plate),
                (no_check, strict),
            )
        },
    )
    .map_err(|error| {
        gcode.flush(&mut args.diagnostics);
        if matches!(error, ares_core::SliceError::InvalidValuesInProject(_)) {
            return crate::failure::slice_error_to_failure(
                error,
                &version_report,
                #[cfg(target_os = "linux")]
                0,
            )
            .with_upward_report(std::mem::take(&mut upward_report));
        }
        if matches!(error, SliceError::GroundFacePointMiss) {
            return crate::direct_stl::ground::point_miss_failure(
                &version_report,
                Some(&mut args.diagnostics),
            );
        }
        if matches!(
            &error,
            SliceError::InvalidInput(message)
                if message
                    == "cannot export assembled multi-object or multi-plate saved 3MF without --arrange 1"
        ) {
            archive::report_staging_open_failure(output, &mut args.diagnostics);
        }
        CliFailure::project_export_with_destination(
            &version_report,
            output,
            false,
            format!("Failed exporting 3mf files. {error}"),
        )
        .with_upward_report(std::mem::take(&mut upward_report))
    })?;
    gcode.flush(&mut args.diagnostics);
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
            super::options::ExportSuccessReports {
                upward: &upward_report,
                downward: &[],
                sliced_plate,
                completed: &completed,
            },
        );
    }
    Ok(())
}
