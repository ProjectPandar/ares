use std::{io, path::Path};

use ares_core::{ConfigOverrides, SliceError};

use crate::{
    args::{Action, DirectSliceArgs, ProjectActionArgs},
    diagnostics::DiagnosticLog,
    failure::{CliFailure, slice_error_to_failure},
    preset_sources::ExportPresets,
};

pub(super) fn settings_export_failure(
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

pub(crate) fn warn_bed_default(
    log: Option<&mut crate::diagnostics::DiagnosticLog>,
    project: &ares_core::CliPresetProject,
    overrides: &ares_core::ConfigOverrides,
    settings: &[ares_core::LoadSettingsFile<'_>],
    files: &ExportPresets,
) {
    if let Some(log) = log {
        log.bed_default_warning(
            overrides,
            project.bed_default_applies(overrides),
            crate::preset_sources::has_named_machine(settings, &files.sources),
        );
    }
}

pub(crate) fn reject_export_stdout_conflicts(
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

pub(crate) struct SavedExport<'a> {
    pub input: &'a Path,
    /// Another input follows, so the run's BBL flag is off (`OrcaSlicer.cpp:1740`).
    pub followed: bool,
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
    pub selection: Option<i32>,
}

pub(crate) fn saved_export<'a>(
    args: &'a DirectSliceArgs,
    report: &'a Path,
    overrides: &'a ConfigOverrides,
) -> SavedExport<'a> {
    SavedExport {
        input: &args.inputs[0],
        followed: args.inputs.len() > 1,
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
        selection: args.selection,
    }
}
