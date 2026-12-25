use std::{
    fs, io,
    io::Write,
    path::{Path, PathBuf},
};

use ares_core::{
    CliPresetProject, ConfigOverrides, LoadSettingsRequest, SettingsArrange, SliceError,
};

use crate::{
    args::{Action, DirectSliceArgs},
    diagnostics::DiagnosticLog,
    failure::{CliFailure, slice_error_to_failure},
    preset_sources::{ExportPresets, as_load_settings_files},
    slice_plates::PlateOptions,
};

mod request;
use request::saved_export_from_plates;
pub(crate) use request::{SavedExport, saved_export};

pub(super) type Pending = Option<(PathBuf, Result<Vec<u8>, CliFailure>)>;
pub(super) fn prepare(
    args: &DirectSliceArgs,
    report: &Path,
    overrides: &ConfigOverrides,
) -> Result<Pending, CliFailure> {
    let Some(destination) = args.export_settings.as_deref() else {
        return Ok(None);
    };
    let request = saved_export(args, report, overrides);
    let document = export_json(&request, None, None, false, (None, None)).map(|(json, _)| json);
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
    let document = export_json(&request, None, None, false, (None, None)).map(|(json, _)| json);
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
    let (json, upward) = export_json(
        &request,
        Some(&mut args.diagnostics),
        Some(&mut *warnings),
        true,
        (preloaded, arrange),
    )?;
    #[cfg(target_os = "linux")]
    pipe.loading_finished();
    crate::direct_stl::repetitions::admit(args, &report)
        .map_err(|failure| failure.with_upward_report(upward.clone()))?;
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
    (preloaded, arrange): (Option<CliPresetProject>, Option<SettingsArrange>),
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
    if request.followed {
        opened.followed_by_input();
    }
    if let Some(arrange) = arrange {
        opened.arrange_for_settings(arrange);
    }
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
            upward_report = crate::compatible_machine::project_upward(&opened, None)?;
        }
        export_explicit(opened, request, diagnostics, warnings)?
    } else if !opened.is_bbl_family_3mf() {
        let resources = crate::installed_resources::resolve(None)?;
        let catalog = crate::project_presets::load_resources_catalog(&resources)?;
        opened
            .export_settings_with_catalog(&catalog, request.overrides)
            .map_err(|error| settings_export_failure(error, request, diagnostics, Vec::new()))?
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
            .map_err(|error| settings_export_failure(error, request, diagnostics, mixed_upward))?
    };
    Ok((json, upward_report))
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
            let upward = if matches!(error, SliceError::MachineSwitchDefaultProcess { .. }) {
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
    warnings: Option<&mut crate::PositionalWarnings>,
) -> Result<Vec<u8>, CliFailure> {
    let files = {
        let mut ctx = crate::preset_sources::PresetReadContext::new(
            request.datadir,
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
    let (refresh, catalog) = crate::native_refresh::load_for_explicit_export(
        project.is_bbl_family_3mf(),
        request,
        (source, project.is_cli_bbl_3mf()),
        &load_request,
        log.as_deref_mut(),
    )?;
    if project.is_cli_bbl_3mf() {
        crate::compatible_machine::prepare_replacement_upward(
            &mut project,
            None,
            refresh.as_ref(),
        )?;
    }
    let upward = crate::compatible_machine::project_upward(&project, refresh.as_ref())?;
    project
        .export_settings_with_load_settings(
            (&load_request, request.overrides),
            request.enable_timelapse,
            (refresh.as_ref(), catalog.as_ref()),
            (request.uptodate, request.actions.skip_modified_gcodes),
        )
        .map_err(|error| {
            crate::preset_sources::log_preset_option_failure(&error, log.as_deref_mut());
            settings_export_failure(error, request, log, upward)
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
