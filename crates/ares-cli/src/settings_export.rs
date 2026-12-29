use std::{fs, io, path::Path};

use ares_core::{
    CliPresetProject, ConfigOverrides, LoadSettingsRequest, SettingsArrange, SliceError,
};

mod write;
pub(super) use write::write;

type ExportSettingsOutput = (Vec<u8>, Vec<String>, Vec<String>);

use crate::{
    args::DirectSliceArgs,
    diagnostics::DiagnosticLog,
    failure::{CliFailure, slice_error_to_failure},
    preset_sources::{ExportPresets, as_load_settings_files},
};

mod request;
pub(super) use request::reject_export_stdout_conflicts;
pub(crate) use request::{SavedExport, saved_export};

pub(super) fn run(
    (input, destination): (&Path, &Path),
    args: &mut DirectSliceArgs,
    overrides: &ConfigOverrides,
    (warnings, write_report, _pipe): (
        &mut crate::PositionalWarnings,
        bool,
        &crate::progress_pipe::ProgressPipe,
    ),
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    let report = args
        .outputdir
        .as_deref()
        .unwrap_or_else(|| Path::new("."))
        .join("result.json");
    #[cfg(not(target_os = "linux"))]
    let _ = write_report;
    crate::preset_sources::apply_default_filament(
        &mut args.load_filaments,
        args.load_defaultfila,
        &report,
    )?;
    let request = SavedExport {
        input,
        followed: args.inputs.len() > 1,
        report: &report,
        allow_newer_file: args.allow_newer_file,
        load_settings: args
            .load_settings
            .as_deref()
            .map(crate::preset_sources::borrow_preset_labels),
        load_filaments: args
            .load_filaments
            .as_deref()
            .map(crate::preset_sources::borrow_preset_labels),
        datadir: args.datadir.as_deref(),
        actions: &args.project_actions,
        uptodate: args.uptodate,
        uptodate_settings: args.uptodate_settings.as_deref(),
        uptodate_filaments: args.uptodate_filaments.as_deref(),
        enable_timelapse: args.enable_timelapse,
        overrides,
        transforms: args.saved_transform.ordered(),
        selection: args.selection,
    };
    let preloaded = admission.take();
    // OrcaSlicer.cpp:1545,1768: only a run that ends with the BBL 3MF starts unarranged.
    let arranges = args.arrange.forced()
        || (!args.arrange.disabled()
            && (request.followed
                || preloaded
                    .as_ref()
                    .is_some_and(|project| !project.is_bbl_family_3mf())));
    let arrange = if arranges {
        Some(SettingsArrange {
            later: admission.take_later_models(&report)?,
            allow_rotations: args.arrange.allow_rotations,
            allow_multicolor_oneplate: args.arrange.allow_multicolor_oneplate,
        })
    } else {
        None
    };
    let (json, upward, downward) = export_json(
        &request,
        Some(&mut args.diagnostics),
        warnings,
        true,
        (preloaded, arrange),
    )?;
    crate::direct_stl::repetitions::admit(args, &report)
        .map_err(|failure| failure.with_upward_report(upward.clone()))?;
    crate::direct_stl::export_settings::write_oriented(args, destination, &json)?;
    #[cfg(target_os = "linux")]
    if write_report {
        crate::result_json::write_action_result_with_downward(
            &report,
            (0, "Success."),
            (0, args.strict_enabled()),
            (&upward, &downward),
            &warnings.take(),
        );
    }
    #[cfg(not(target_os = "linux"))]
    let _ = (upward, downward);
    Ok(())
}

fn export_json(
    request: &SavedExport<'_>,
    mut diagnostics: Option<&mut DiagnosticLog>,
    warnings: &mut crate::PositionalWarnings,
    upward: bool,
    (preloaded, arrange): (Option<CliPresetProject>, Option<SettingsArrange>),
) -> Result<ExportSettingsOutput, CliFailure> {
    let mut opened = match preloaded {
        Some(project) => project,
        None => {
            let project = fs::read(request.input)?;
            CliPresetProject::open_3mf(
                project,
                request.allow_newer_file,
                &request.input.to_string_lossy(),
            )
            .map_err(|error| {
                if matches!(
                    error,
                    SliceError::FileVersionNotSupported
                        | SliceError::ModelRead(_)
                        | SliceError::ModelConfigParse(_)
                        | SliceError::EmbeddedPresetIni(_)
                ) {
                    CliFailure::positional_project_load_error(
                        error,
                        request.input,
                        request.report,
                        #[cfg(target_os = "linux")]
                        0,
                    )
                } else {
                    io::Error::other(error).into()
                }
            })?
        }
    };
    if request.followed {
        opened.followed_by_input();
    }
    if let Some(selection) = request.selection
        && let Some(project) = opened.project_mut()
    {
        project
            .prepare_cli_plate_scope(selection)
            .map_err(|error| {
                slice_error_to_failure(
                    error,
                    request.report,
                    #[cfg(target_os = "linux")]
                    0,
                )
            })?;
    }
    if let Some(arrange) = arrange {
        opened.arrange_for_settings(arrange);
    }
    opened
        .apply_cli_transforms(request.transforms)
        .map_err(|error| {
            slice_error_to_failure(
                error,
                request.report,
                #[cfg(target_os = "linux")]
                0,
            )
        })?;
    let explicit = request.load_settings.is_some() || request.load_filaments.is_some();
    let context = request
        .actions
        .context(ares_core::SlicerContext::new(0))
        .with_tree_support_diagnostic(&crate::diagnostics::tree_support_diagnostic)
        .with_orientation_diagnostic(&crate::orientation::print);
    let post_process = opened
        .check_post_process(&context)
        .map_err(io::Error::other);
    if post_process.is_ok() {
        warnings.record(request.input, request.report, opened.substitutions());
    }
    if explicit {
        post_process?;
    }
    opened
        .apply_uptodate_unmarked((
            request.uptodate,
            request.load_settings.is_some(),
            request.load_filaments.is_some(),
        ))
        .map_err(io::Error::other)?;
    let identity = opened.saved_printer_identity();
    let targets = crate::downward::load(
        request.actions,
        request.report,
        (identity.as_ref(), None),
        warnings,
    )?;
    let downward = opened
        .project()
        .map(|project| project.check_downward(request.selection.unwrap_or(0), &targets))
        .unwrap_or_default();
    let source = opened.upward_source().map_err(io::Error::other)?;
    let mut upward_report = Vec::new();
    let json = if explicit {
        if upward {
            upward_report = crate::compatible_machine::project_upward(&opened, None)?;
        }
        export_explicit(opened, request, diagnostics, warnings)?
    } else if !opened.is_bbl_family_3mf() {
        if let Some(log) = diagnostics.as_deref_mut().filter(|_| request.uptodate) {
            log.variant_misses(None, (&[], None));
        }
        let resources = crate::installed_resources::resolve(None)?;
        let catalog = crate::project_presets::load_resources_catalog(&resources)?;
        let catalog_upward = if upward {
            crate::compatible_machine::project_upward(&opened, None)?
        } else {
            Vec::new()
        };
        let json = opened
            .export_settings_with_catalog(&catalog, request.overrides)
            .map_err(|error| {
                settings_export_failure(error, request, diagnostics, catalog_upward.clone())
            })?;
        if upward {
            upward_report = catalog_upward;
        }
        json
    } else {
        let presets = LoadSettingsRequest {
            settings: &[],
            filaments: &[],
            loaded_sources: None,
            overrides: request.overrides,
        };
        let (refresh, catalog) = crate::native_refresh::load_for_saved_export(
            request,
            (source, opened.is_cli_bbl_3mf()),
            &presets,
            diagnostics.as_deref_mut(),
        )?;
        let mixed_upward = crate::compatible_machine::project_upward(&opened, refresh.as_ref())?;
        if upward {
            upward_report.clone_from(&mixed_upward);
        }
        if let Some(log) = diagnostics.as_deref_mut() {
            log.project_vendors(
                source,
                (&[], &[], None),
                (refresh.as_ref(), catalog.as_ref(), request.uptodate),
                None,
            );
        }
        let (json, bed_reduction) = opened
            .export_settings_with_refresh(
                (&presets, request.overrides),
                refresh.as_ref(),
                catalog.as_ref(),
                (request.uptodate, request.actions.skip_modified_gcodes),
            )
            .map_err(|error| {
                settings_export_failure(error, request, diagnostics.as_deref_mut(), mixed_upward)
            })?;
        if let Some((old, new)) = bed_reduction
            && let Some(log) = diagnostics
        {
            log.bed_reduction(old, new);
        }
        json
    };
    Ok((json, upward_report, downward))
}

fn settings_export_failure(
    error: SliceError,
    request: &SavedExport<'_>,
    log: Option<&mut DiagnosticLog>,
    upward: Vec<String>,
) -> CliFailure {
    match error {
        SliceError::MixedFilamentInvalid { .. } => {
            crate::failure::mixed_filament_load_failure(error, request.report, upward)
        }
        SliceError::NewMachineNotSupported {
            ref printer_name,
            ref system_name,
        } => {
            if let Some(log) = log {
                log.new_machine_not_supported(printer_name, system_name);
            }
            slice_error_to_failure(
                error,
                request.report,
                #[cfg(target_os = "linux")]
                0,
            )
        }
        SliceError::PresetAdmission(_)
        | SliceError::ProcessNotCompatible
        | SliceError::MachineSwitchDefaultProcess { .. }
        | SliceError::InvalidValuesInProject(_)
        | SliceError::InvalidPresetFile(_)
        | SliceError::FilamentSupportCount { .. }
        | SliceError::FilamentSupportPaletteMismatch { .. }
        | SliceError::UnsupportedPresetSource { .. } => {
            if matches!(error, SliceError::ProcessNotCompatible)
                && let Some(log) = log
            {
                log.process_not_compatible();
            }
            let upward = if matches!(
                error,
                SliceError::MachineSwitchDefaultProcess { .. }
                    | SliceError::InvalidValuesInProject(_)
            ) {
                upward
            } else {
                Vec::new()
            };
            slice_error_to_failure(
                error,
                request.report,
                #[cfg(target_os = "linux")]
                0,
            )
            .with_upward_report(upward)
        }
        other => io::Error::other(other).into(),
    }
}

fn export_explicit(
    mut project: CliPresetProject,
    request: &SavedExport<'_>,
    mut log: Option<&mut DiagnosticLog>,
    warnings: &mut crate::PositionalWarnings,
) -> Result<Vec<u8>, CliFailure> {
    let mut ctx = crate::preset_sources::PresetReadContext::new(
        request.datadir,
        request.report,
        log.as_deref_mut(),
        Some(warnings),
    );
    let files = ExportPresets::load(
        request.datadir,
        request.load_settings.as_deref().unwrap_or_default(),
        request.load_filaments.as_deref().unwrap_or_default(),
        &mut ctx,
    )?;
    let settings = as_load_settings_files(&files.settings);
    let filaments = as_load_settings_files(&files.filaments);
    if let Some(log) = log.as_deref_mut() {
        log.bed_default_warning(
            request.overrides,
            project.bed_default_applies(request.overrides),
            crate::preset_sources::has_named_machine(&settings, &files.sources),
        );
    }
    let load_request = files.request(&settings, &filaments, request.overrides);
    // OrcaSlicer.cpp:3197-3199 still refreshes retained machine/process values
    // when --load-filaments supplies explicit filament files.
    let source = project.upward_source().map_err(io::Error::other)?;
    let (refresh, catalog) = crate::native_refresh::load_for_explicit_export(
        project.is_bbl_family_3mf(),
        request,
        (source, project.is_cli_bbl_3mf()),
        &load_request,
        log.as_deref_mut(),
    )?;
    if let Some(log) = log.as_deref_mut() {
        let files = (&settings[..], &filaments[..], Some(&files.sources));
        let refresh = (refresh.as_ref(), catalog.as_ref(), request.uptodate);
        log.project_vendors(source, files, refresh, None);
    }
    if project.is_cli_bbl_3mf() {
        crate::compatible_machine::prepare_replacement_upward(
            &mut project,
            None,
            refresh.as_ref(),
        )?;
    }
    let upward = crate::compatible_machine::project_upward(&project, refresh.as_ref())?;
    let (json, bed_reduction) = project
        .export_settings_with_load_settings(
            (&load_request, request.overrides),
            request.enable_timelapse,
            (refresh.as_ref(), catalog.as_ref()),
            (request.uptodate, request.actions.skip_modified_gcodes),
        )
        .map_err(|error| {
            crate::preset_sources::log_preset_option_failure(&error, log.as_deref_mut());
            settings_export_failure(error, request, log.as_deref_mut(), upward)
        })?;
    if let Some((old, new)) = bed_reduction
        && let Some(log) = log
    {
        log.bed_reduction(old, new);
    }
    Ok(json)
}
