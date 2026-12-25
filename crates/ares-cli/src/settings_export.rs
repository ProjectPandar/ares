use std::{
    fs, io,
    io::Write,
    path::{Path, PathBuf},
};

use ares_core::{CliPresetProject, ConfigOverrides, LoadSettingsRequest, SliceError};

use crate::{
    args::{Action, DirectSliceArgs, ProjectActionArgs},
    diagnostics::DiagnosticLog,
    failure::{CliFailure, slice_error_to_failure},
    preset_sources::{ExportPresets, as_load_settings_files},
    slice_plates::PlateOptions,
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
}

pub(super) type Pending = Option<(PathBuf, Result<Vec<u8>, CliFailure>)>;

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
    }
}

fn saved_export_from_plates<'a>(
    args: &'a PlateOptions<'a>,
    report: &'a Path,
    overrides: &'a ConfigOverrides,
) -> SavedExport<'a> {
    SavedExport {
        input: args.input,
        report,
        allow_newer_file: args.allow_newer_file,
        load_settings: args.load_settings.clone(),
        load_filaments: args.load_filaments.clone(),
        datadir: args.datadir,
        actions: args.actions,
        uptodate: args.uptodate,
        uptodate_settings: args.uptodate_settings,
        uptodate_filaments: args.uptodate_filaments,
        enable_timelapse: args.enable_timelapse,
        overrides,
    }
}

pub(super) fn prepare(
    args: &DirectSliceArgs,
    report: &Path,
    overrides: &ConfigOverrides,
) -> Result<Pending, CliFailure> {
    let Some(destination) = args.export_settings.as_deref() else {
        return Ok(None);
    };
    let request = saved_export(args, report, overrides);
    let document = export_json(&request, None, None, false, None).map(|(json, _)| json);
    if args.actions.before_slice(Action::ExportSettings) {
        write(destination, &document?)?;
        Ok(None)
    } else {
        Ok(Some((destination.to_owned(), document)))
    }
}

pub(super) fn prepare_plates(
    args: &PlateOptions<'_>,
    report: &Path,
    overrides: &ConfigOverrides,
) -> Result<Pending, CliFailure> {
    let Some(destination) = args.export_settings else {
        return Ok(None);
    };
    let request = saved_export_from_plates(args, report, overrides);
    let document = export_json(&request, None, None, false, None).map(|(json, _)| json);
    if args.export_before_slice {
        write(destination, &document?)?;
        Ok(None)
    } else {
        Ok(Some((destination.to_owned(), document)))
    }
}

pub(super) fn finish(pending: Pending) -> Result<(), CliFailure> {
    if let Some((destination, document)) = pending {
        write(&destination, &document?)?;
    }
    Ok(())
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
    warnings: &mut crate::PositionalWarnings,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    #[cfg(target_os = "linux")]
    let pipe = crate::progress_pipe::ProgressPipe::start_project(args);
    let report = args
        .outputdir
        .as_deref()
        .unwrap_or_else(|| Path::new("."))
        .join("result.json");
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
    };
    let preloaded = admission.take();
    let (json, upward) = export_json(
        &request,
        Some(&mut args.diagnostics),
        Some(&mut *warnings),
        true,
        preloaded,
    )?;
    #[cfg(target_os = "linux")]
    pipe.loading_finished();
    write(destination, &json)?;
    #[cfg(target_os = "linux")]
    crate::result_json::write_action_result(
        &report,
        (0, "Success."),
        (0, args.strict_enabled()),
        &upward,
        &warnings.take(),
    );
    #[cfg(not(target_os = "linux"))]
    let _ = upward;
    #[cfg(target_os = "linux")]
    pipe.finish_project();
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
        if let Some(log) = diagnostics.as_deref_mut().filter(|_| request.uptodate) {
            log.variant_misses(None, (&[], None));
        }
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
                (refresh.as_ref(), catalog.as_ref(), request.uptodate),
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
    if let Some(log) = log.as_deref_mut() {
        let files = (&settings[..], &filaments[..], Some(&files.sources));
        let refresh = (refresh.as_ref(), None, request.uptodate);
        log.project_vendors(source, files, refresh, None);
    }
    project
        .export_settings_with_load_settings(
            &load_request,
            request.enable_timelapse,
            request.overrides,
            (
                refresh.as_ref(),
                request.uptodate,
                request.actions.skip_modified_gcodes,
            ),
        )
        .map_err(|error| {
            crate::preset_sources::log_preset_option_failure(&error, log.as_deref_mut());
            settings_export_failure(error, request, log)
        })
}

pub(super) fn write(destination: &Path, json: &[u8]) -> Result<(), CliFailure> {
    if destination == Path::new("-") {
        io::stdout().lock().write_all(json)?;
    } else {
        // ConfigBase::save_to_json serializes before replacing the destination.
        let parent = destination.parent().filter(|p| !p.as_os_str().is_empty());
        let mut file = tempfile::NamedTempFile::new_in(parent.unwrap_or_else(|| Path::new(".")))?;
        file.write_all(json)?;
        file.persist(destination).map_err(|error| error.error)?;
    }
    Ok(())
}
