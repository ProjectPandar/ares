use std::path::Path;

use ares_core::ConfigOverrides;

use crate::{
    args::{Action, DirectSliceArgs, ProjectActionArgs},
    failure::CliFailure,
    slice_plates::PlateOptions,
};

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
    }
}

pub(super) fn saved_export_from_plates<'a>(
    args: &'a PlateOptions<'a>,
    report: &'a Path,
    overrides: &'a ConfigOverrides,
) -> SavedExport<'a> {
    SavedExport {
        input: args.input,
        followed: false,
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
