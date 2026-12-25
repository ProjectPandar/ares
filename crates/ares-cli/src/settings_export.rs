use std::{fs, io, io::Write, path::Path};

use ares_core::{CliPresetProject, ConfigOverrides, LoadSettingsRequest, SliceError};

use crate::{
    args::{Action, DirectSliceArgs, ProjectActionArgs},
    diagnostics::DiagnosticLog,
    failure::{CliFailure, slice_error_to_failure},
    preset_sources::{ExportPresets, as_load_settings_files},
};

pub(crate) struct SavedExport<'a> {
    pub input: &'a Path,
    pub report: &'a Path,
    pub allow_newer_file: bool,
    pub load_settings: Option<Vec<&'a str>>,
    pub load_filaments: Option<Vec<&'a str>>,
    pub datadir: Option<&'a Path>,
    pub actions: &'a ProjectActionArgs,
    pub uptodate: bool,
    pub uptodate_settings: Option<&'a str>,
    pub uptodate_filaments: Option<&'a str>,
    pub enable_timelapse: bool,
    pub overrides: &'a ConfigOverrides,
    pub transforms: &'a [ares_core::CliSavedProjectTransform],
}

pub(crate) fn saved_export<'a>(
    args: &'a DirectSliceArgs,
    report: &'a Path,
    overrides: &'a ConfigOverrides,
) -> SavedExport<'a> {
    SavedExport {
        input: &args.inputs[0],
        report,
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
    }
}

pub(super) fn reject_export_stdout_conflicts(
    args: &DirectSliceArgs,
    _output: &Path,
) -> Result<(), CliFailure> {
    if args.export_settings.as_deref() != Some(Path::new("-")) {
        return Ok(());
    }
    // OrcaSlicer.cpp:1453–1467 checks actions in argv order before transforms.
    let flag = if args.selection.is_some() && !args.actions.before_slice(Action::Export3mf) {
        "slice"
    } else {
        "export-3mf"
    };
    Err(CliFailure::invalid_parameters(
        #[cfg(target_os = "linux")]
        _output,
        format!("--export-settings - cannot be combined with --{flag}\n"),
    ))
}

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
    let request = SavedExport {
        input,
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
    };
    let preloaded = admission.take();
    let (json, upward) = export_json(
        &request,
        Some(&mut args.diagnostics),
        Some(&mut *warnings),
        true,
        preloaded,
    )?;
    write(destination, &json)?;
    #[cfg(target_os = "linux")]
    if write_report {
        crate::result_json::write_action_result(
            &report,
            (0, "Success."),
            (0, args.strict_enabled()),
            &upward,
            &warnings.take(),
        );
    }
    #[cfg(not(target_os = "linux"))]
    let _ = upward;
    Ok(())
}

fn export_json(
    request: &SavedExport<'_>,
    mut diagnostics: Option<&mut DiagnosticLog>,
    mut warnings: Option<&mut crate::PositionalWarnings>,
    upward: bool,
    preloaded: Option<CliPresetProject>,
) -> Result<(Vec<u8>, Vec<String>), CliFailure> {
    let mut opened = match preloaded {
        Some(project) => project,
        None => {
            let project = fs::read(request.input)?;
            CliPresetProject::open_3mf(project, request.allow_newer_file).map_err(|error| {
                if matches!(
                    error,
                    SliceError::FileVersionNotSupported | SliceError::ModelRead(_)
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
        .with_tree_support_diagnostic(&crate::diagnostics::tree_support_diagnostic);
    let post_process = opened
        .check_post_process(&context)
        .map_err(io::Error::other);
    if post_process.is_ok()
        && let Some(warnings) = warnings.as_deref_mut()
    {
        warnings.record(request.input, request.report, opened.substitutions());
    }
    if explicit {
        post_process?;
    }
    opened
        .apply_uptodate_compatible_printers((request.uptodate, request.load_settings.is_some()))
        .map_err(io::Error::other)?;
    let source = opened.upward_source().map_err(io::Error::other)?;
    let mut upward_report = Vec::new();
    let json = if explicit {
        if upward {
            upward_report = crate::compatible_machine::export_upward(source, None)?;
        }
        export_explicit(opened, request, diagnostics, warnings)?
    } else if !opened.is_bbl_family_3mf() {
        let resources = crate::installed_resources::resolve(None)?;
        let catalog = crate::project_presets::load_resources_catalog(&resources)?;
        opened
            .export_settings_with_catalog(&catalog, request.overrides)
            .map_err(|error| settings_export_failure(error, request, diagnostics))?
    } else {
        let presets = LoadSettingsRequest {
            settings: &[],
            filaments: &[],
            loaded_sources: None,
            overrides: request.overrides,
        };
        let (refresh, catalog) = crate::native_refresh::load_for_saved_export(
            request,
            source,
            &presets,
            diagnostics.as_deref_mut(),
        )?;
        if upward {
            upward_report = crate::compatible_machine::export_upward(source, refresh.as_ref())?;
        }
        if let Some(log) = diagnostics.as_deref_mut() {
            log.project_vendors(
                source,
                (&[], &[], None),
                (refresh.as_ref(), catalog.as_ref()),
                None,
            );
        }
        opened
            .export_settings_with_refresh(
                (&presets, request.overrides),
                refresh.as_ref(),
                catalog.as_ref(),
                (request.uptodate, request.actions.skip_modified_gcodes),
            )
            .map_err(|error| settings_export_failure(error, request, diagnostics))?
    };
    Ok((json, upward_report))
}

fn settings_export_failure(
    error: SliceError,
    request: &SavedExport<'_>,
    log: Option<&mut DiagnosticLog>,
) -> CliFailure {
    match error {
        SliceError::PresetAdmission(_)
        | SliceError::ProcessNotCompatible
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
            slice_error_to_failure(
                error,
                request.report,
                #[cfg(target_os = "linux")]
                0,
            )
        }
        other => io::Error::other(other).into(),
    }
}

fn export_explicit(
    project: CliPresetProject,
    request: &SavedExport<'_>,
    mut log: Option<&mut DiagnosticLog>,
    warnings: Option<&mut crate::PositionalWarnings>,
) -> Result<Vec<u8>, CliFailure> {
    let files = {
        let mut ctx = crate::preset_sources::PresetReadContext::new(
            request.report,
            log.as_deref_mut(),
            warnings,
        );
        ExportPresets::load(
            request.datadir,
            request.load_settings.as_deref().unwrap_or_default(),
            request.load_filaments.as_deref().unwrap_or_default(),
            &mut ctx,
        )?
    };
    let settings = as_load_settings_files(&files.settings);
    let filaments = as_load_settings_files(&files.filaments);
    let load_request = files.request(&settings, &filaments, request.overrides);
    // OrcaSlicer.cpp:3197-3199 still refreshes retained machine/process values
    // when --load-filaments supplies explicit filament files.
    let source = project.upward_source().map_err(io::Error::other)?;
    let (refresh, _) = crate::native_refresh::load_for_explicit_export(
        project.is_bbl_family_3mf(),
        request,
        source,
        &load_request,
        log.as_deref_mut(),
    )?;
    match project.export_settings_with_load_settings(
        &load_request,
        request.enable_timelapse,
        request.overrides,
        (
            refresh.as_ref(),
            request.uptodate,
            request.actions.skip_modified_gcodes,
        ),
    ) {
        Ok(json) => Ok(json),
        Err(error) => {
            crate::preset_sources::log_preset_option_failure(&error, log.as_deref_mut());
            Err(settings_export_failure(error, request, log))
        }
    }
}

pub(super) fn write(destination: &Path, json: &[u8]) -> Result<(), CliFailure> {
    if destination == Path::new("-") {
        io::stdout().lock().write_all(json)?;
    } else {
        // ConfigBase::save_to_json serializes before replacing the destination.
        let parent = destination
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        file.write_all(json)?;
        file.persist(destination).map_err(|error| error.error)?;
    }
    Ok(())
}
