use std::{ffi::OsStr, fs, io, path::Path};

use ares_core::{CliInspectOptions, CliModel, OrientationDiagnostic, Project};

use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, preset_stage_failure, slice_error_to_failure},
    preset_sources::{ExportPresets, PresetReadContext, as_load_settings_files},
};

pub(super) struct LoadedInspect {
    pub(super) project: Project,
    pub(super) sources: Vec<String>,
    #[cfg(target_os = "linux")]
    pub(super) upward: Option<Vec<String>>,
}

pub(super) fn load(
    args: &mut DirectSliceArgs,
    output: &Path,
    admission: &mut crate::first_3mf::Admission,
    orient: Option<OrientationDiagnostic<'_>>,
) -> Result<(Project, Vec<String>), CliFailure> {
    let loaded = load_with_upward(args, output, admission, orient)?;
    Ok((loaded.project, loaded.sources))
}

pub(super) fn load_with_upward(
    args: &mut DirectSliceArgs,
    output: &Path,
    admission: &mut crate::first_3mf::Admission,
    orient: Option<OrientationDiagnostic<'_>>,
) -> Result<LoadedInspect, CliFailure> {
    let report = output.join("result.json");
    let has_presets = args.load_settings.is_some() || args.load_filaments.is_some();
    let saved_first_refresh = admission
        .project()
        .is_some_and(|project| !project.is_plain_3mf());
    let presets = load_presets(args, &report)?;
    if args.uptodate && !saved_first_refresh {
        let settings = as_load_settings_files(&presets.settings);
        args.diagnostics
            .variant_misses(None, (&settings, Some(&presets.sources)));
    }
    let (models, saved_refreshed, _upward_machines) = if admission
        .project()
        .is_some_and(|project| !project.is_plain_3mf())
    {
        let preloaded = admission.take().expect("checked above");
        let settings = as_load_settings_files(&presets.settings);
        let filaments = as_load_settings_files(&presets.filaments);
        let request = ares_core::LoadSettingsRequest {
            settings: &settings,
            filaments: &filaments,
            loaded_sources: Some(&presets.sources),
            overrides: &args.print_overrides,
        };
        let refresh_args = crate::native_refresh::SavedProjectRefresh {
            datadir: args.datadir.as_deref(),
            report: &report,
            uptodate: args.uptodate,
            uptodate_settings: args.uptodate_settings.as_deref(),
            uptodate_filaments: args.uptodate_filaments.as_deref(),
            enable_timelapse: args.enable_timelapse,
            skip_modified_gcodes: args.project_actions.skip_modified_gcodes,
            selection: args.selection,
        };
        let (refreshed, upward) = crate::native_refresh::refresh_saved_project(
            preloaded,
            &request,
            &refresh_args,
            &mut args.diagnostics,
        )?;
        let first_name = crate::first_3mf::first_input_name(args);
        let models = admission.take_models_with_first(
            Some(CliModel::first_open_project(refreshed, &first_name)),
            args,
            &report,
            has_presets.then_some(&presets),
        )?;
        (models, true, Some(upward))
    } else {
        (
            admission.take_models(args, &report, has_presets.then_some(&presets))?,
            false,
            None,
        )
    };
    #[cfg(target_os = "linux")]
    let upward = _upward_machines.filter(|names| !names.is_empty());
    let (project, sources) =
        load_models_inner(args, &report, models, &presets, (orient, saved_refreshed))?;
    Ok(LoadedInspect {
        project,
        sources,
        #[cfg(target_os = "linux")]
        upward,
    })
}

pub(super) fn load_models(
    args: &mut DirectSliceArgs,
    output: &Path,
    models: Vec<CliModel>,
    orient: Option<OrientationDiagnostic<'_>>,
) -> Result<(Project, Vec<String>), CliFailure> {
    let report = output.join("result.json");
    let presets = load_presets(args, &report)?;
    load_models_with(args, &report, models, &presets, orient)
}

pub(super) fn load_optional_presets(
    args: &mut DirectSliceArgs,
    report: &Path,
) -> Result<Option<ExportPresets>, CliFailure> {
    load_optional_presets_with_warnings(args, report, None)
}

pub(super) fn load_optional_presets_with_warnings(
    args: &mut DirectSliceArgs,
    report: &Path,
    warnings: Option<&mut crate::PositionalWarnings>,
) -> Result<Option<ExportPresets>, CliFailure> {
    if args.load_settings.is_none() && args.load_filaments.is_none() {
        return Ok(None);
    }
    load_presets_with_warnings(args, report, warnings).map(Some)
}

fn load_presets(args: &mut DirectSliceArgs, report: &Path) -> Result<ExportPresets, CliFailure> {
    load_presets_with_warnings(args, report, None)
}

fn load_presets_with_warnings(
    args: &mut DirectSliceArgs,
    report: &Path,
    warnings: Option<&mut crate::PositionalWarnings>,
) -> Result<ExportPresets, CliFailure> {
    crate::preset_sources::apply_default_filament(
        &mut args.load_filaments,
        args.load_defaultfila,
        report,
    )?;
    let has_mesh = args.inputs.iter().any(|path| {
        matches!(
            crate::input_extension(path).as_deref(),
            Some("stl" | "obj" | "amf")
        )
    });
    let presets = if has_mesh {
        ExportPresets::load_stl(args, report, warnings)?
    } else {
        let mut ctx = PresetReadContext::new(
            args.datadir.as_deref(),
            report,
            Some(&mut args.diagnostics),
            warnings,
        );
        ExportPresets::load(
            args.datadir.as_deref(),
            args.load_settings.as_deref().unwrap_or_default(),
            args.load_filaments.as_deref().unwrap_or_default(),
            &mut ctx,
        )?
    };
    if args.load_settings.is_some() || args.load_filaments.is_some() {
        presets.validate(report)?;
    }
    Ok(presets)
}

/// Load the models with preset files that are already read. A saved first project comes
/// with them merged (`Admission::take_models`).
pub(super) fn load_models_with(
    args: &mut DirectSliceArgs,
    report: &Path,
    models: Vec<CliModel>,
    presets: &ExportPresets,
    orient: Option<OrientationDiagnostic<'_>>,
) -> Result<(Project, Vec<String>), CliFailure> {
    load_models_inner(args, report, models, presets, (orient, false))
}

fn load_models_inner(
    args: &mut DirectSliceArgs,
    report: &Path,
    models: Vec<CliModel>,
    presets: &ExportPresets,
    (orient, saved_refreshed): (Option<OrientationDiagnostic<'_>>, bool),
) -> Result<(Project, Vec<String>), CliFailure> {
    if let Some(message) = args.saved_transform.take_ground_error() {
        return Err(crate::direct_stl::ground::parse_failure_logged(
            message,
            report,
            &mut args.diagnostics,
        ));
    }
    crate::failure::technology_without_presets(args, report)?;
    if !saved_refreshed {
        let settings = as_load_settings_files(&presets.settings);
        args.diagnostics.bed_default_warning(
            &args.print_overrides,
            !args.print_overrides.has_override("curr_bed_type"),
            crate::preset_sources::has_named_machine(&settings, &presets.sources),
        );
    }
    if args.selection.is_none() {
        crate::direct_stl::repetitions::admit(args, report)?;
    }
    if let Err(failure) = args.saved_transform.validate_scale(report) {
        if let Some(ratio) = args.saved_transform.invalid_scale_ratio() {
            args.diagnostics
                .error(format_args!("Invalid params:invalid scale ratio {ratio}"));
        }
        return Err(failure);
    }
    let sources: Vec<String> = args
        .inputs
        .iter()
        .map(|input_path| {
            let resolved = crate::positional_warnings::resolve_input(input_path);
            source_string(resolved.as_os_str())
        })
        .collect();
    let filenames = input_filenames(args);
    let filenames: Vec<&str> = filenames.iter().map(String::as_str).collect();
    let options = inspect_options(
        args,
        &presets.sources,
        orient.filter(|_| args.effective_orient()),
        saved_refreshed,
        None,
    );
    let mut project = ares_core::load_cli_inspect_project_from_models(
        models,
        &filenames,
        (
            &as_load_settings_files(&presets.settings),
            &as_load_settings_files(&presets.filaments),
        ),
        &args.print_overrides,
        options,
    )
    .map_err(|error| map_inspect_error(error, args, report))?;
    if !saved_refreshed {
        let events = project
            .cli_palette_diagnostics(&args.print_overrides)
            .map_err(|error| map_inspect_error(error, args, report))?;
        for event in events {
            args.diagnostics.saved_project_diagnostic(event);
        }
    }
    if let Some((old, new)) = project.take_pending_bed_reduction() {
        args.diagnostics.bed_reduction(old, new);
    }
    Ok((project, sources))
}

/// The model that an action without a slice sees after `--orient 1`
/// (`OrcaSlicer.cpp:5270-5288`); the action itself logs the preset diagnostics.
pub(super) fn load_oriented(
    args: &mut DirectSliceArgs,
    orient: OrientationDiagnostic<'_>,
) -> Result<Project, CliFailure> {
    let output = args.outputdir.clone().unwrap_or_default();
    let report = output.join("result.json");
    let log = std::mem::replace(
        &mut args.diagnostics,
        crate::diagnostics::DiagnosticLog::silent(),
    );
    let loaded = load_oriented_inner(args, &output, &report, orient);
    args.diagnostics = log;
    loaded
}

fn load_oriented_inner(
    args: &mut DirectSliceArgs,
    output: &Path,
    report: &Path,
    orient: OrientationDiagnostic<'_>,
) -> Result<Project, CliFailure> {
    if let Some(message) = args.saved_transform.take_ground_error() {
        return Err(crate::direct_stl::ground::parse_failure_logged(
            message,
            report,
            &mut args.diagnostics,
        ));
    }
    let settings_files = crate::preset_sources::read_preset_files(
        args.load_settings.as_deref().unwrap_or_default(),
    )?;
    let filament_files = crate::preset_sources::read_preset_files(
        args.load_filaments.as_deref().unwrap_or_default(),
    )?;
    let settings = crate::preset_sources::as_load_settings_files(&settings_files);
    let filaments = crate::preset_sources::as_load_settings_files(&filament_files);
    let loaded_sources = crate::preset_sources::sources_for_slice(
        args.datadir.as_deref(),
        (&settings, &filaments),
        Some(&mut args.diagnostics),
        output,
        #[cfg(target_os = "linux")]
        0,
    )?;
    let filenames = input_filenames(args);
    let mut inputs = Vec::with_capacity(args.inputs.len());
    for (input_path, filename) in args.inputs.iter().zip(filenames) {
        let bytes = fs::read(input_path).map_err(|error| {
            if error.kind() == io::ErrorKind::NotFound {
                CliFailure::missing_input(
                    input_path,
                    #[cfg(target_os = "linux")]
                    &output.join("plate_1.gcode"),
                )
            } else {
                error.into()
            }
        })?;
        inputs.push((bytes, filename));
    }
    let mut preloaded = None;
    if let Some((bytes, filename)) = inputs.first()
        && crate::input_extension(&args.inputs[0]).as_deref() == Some("3mf")
    {
        let opened =
            ares_core::CliPresetProject::open_3mf(bytes.clone(), args.allow_newer_file, filename)
                .map_err(|error| {
                slice_error_to_failure(
                    error,
                    report,
                    #[cfg(target_os = "linux")]
                    0,
                )
            })?;
        if !opened.is_plain_3mf() {
            preloaded = opened.into_project().map_err(|error| {
                slice_error_to_failure(
                    error,
                    report,
                    #[cfg(target_os = "linux")]
                    0,
                )
            })?;
        }
    }
    let refs: Vec<(&[u8], &str)> = inputs
        .iter()
        .map(|(bytes, filename)| (bytes.as_slice(), filename.as_str()))
        .collect();
    let options = inspect_options(args, &loaded_sources, Some(orient), false, preloaded);
    ares_core::load_cli_inspect_project_with_options(
        &refs,
        &settings,
        &filaments,
        &args.print_overrides,
        options,
    )
    .map_err(|error| map_inspect_error(error, args, report))
}

fn input_filenames(args: &DirectSliceArgs) -> Vec<String> {
    args.inputs
        .iter()
        .map(|input_path| {
            input_path
                .file_name()
                .map(source_string)
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| "input.stl".to_owned())
        })
        .collect()
}

fn inspect_options<'a>(
    args: &'a DirectSliceArgs,
    loaded_sources: &'a ares_core::LoadedPresetSources,
    orient: Option<OrientationDiagnostic<'a>>,
    saved_refreshed: bool,
    preloaded: Option<Project>,
) -> CliInspectOptions<'a> {
    CliInspectOptions {
        loaded_sources: Some(loaded_sources),
        transforms: args.saved_transform.ordered(),
        arrange: args.arrange.requested().then(|| args.arrange.core_mode()),
        allow_rotations: args.arrange.allow_rotations,
        align_to_y_axis: args.arrange.align_to_y_axis,
        orient,
        ensure_on_bed: args.ensure_on_bed == Some(true),
        enable_timelapse: args.enable_timelapse,
        saved_refreshed,
        preloaded,
        clone_objects: &args.clone_objects,
        load_filament_ids: &args.load_filament_ids,
    }
}

fn map_inspect_error(
    error: ares_core::SliceError,
    args: &mut DirectSliceArgs,
    report: &Path,
) -> CliFailure {
    match error {
        ares_core::SliceError::InvalidInput(_)
            if let Some(input) = crate::project_checks::unreadable_stl(&args.inputs) =>
        {
            CliFailure::invalid_model_input(
                input,
                #[cfg(target_os = "linux")]
                report,
            )
        }
        ares_core::SliceError::GroundFacePointMiss => {
            crate::direct_stl::ground::point_miss_failure(report, Some(&mut args.diagnostics))
        }
        ares_core::SliceError::FileListInvalidOrder => CliFailure::invalid_file_list_order(report),
        error => preset_stage_failure(error, &mut args.diagnostics, report),
    }
}

pub(super) fn source_string(path: &OsStr) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;

        ares_core::replace_invalid_utf8(path.as_bytes())
    }
    #[cfg(not(unix))]
    {
        path.to_string_lossy().into_owned()
    }
}
