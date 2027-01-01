use std::path::Path;

use ares_core::{
    CliPresetProject, LoadSettingsRequest, NativeRefreshPresets, PresetCatalogHandle, Project,
    UpwardMachineSource,
};

use crate::{
    args::DirectSliceArgs,
    diagnostics::DiagnosticLog,
    failure::{CliFailure, is_preset_stage_error, preset_stage_failure, slice_error_to_failure},
    settings_export::{SavedExport, saved_export},
};

use super::{RefreshInputs, load, replacement_mask};

pub(crate) struct SavedProjectRefresh<'a> {
    pub datadir: Option<&'a Path>,
    pub report: &'a Path,
    pub uptodate: bool,
    pub uptodate_settings: Option<&'a str>,
    pub uptodate_filaments: Option<&'a str>,
    pub enable_timelapse: bool,
    pub skip_modified_gcodes: bool,
    pub selection: Option<i32>,
}

/// Compose an admitted saved 3MF with CLI overrides, explicit presets, and
/// `--uptodate` refresh (`OrcaSlicer.cpp:2540-3680,4158-4714`) for non-slice
/// routes (`--export-stl`, `--export-stls`, `--info`, `--inspect-mesh`).
pub(crate) fn refresh_saved_project(
    project: CliPresetProject,
    presets: &LoadSettingsRequest<'_>,
    args: &SavedProjectRefresh<'_>,
    diagnostics: &mut DiagnosticLog,
) -> Result<(Project, Vec<String>), CliFailure> {
    let source = project.upward_source().map_err(|error| {
        slice_error_to_failure(
            error,
            args.report,
            #[cfg(target_os = "linux")]
            0,
        )
    })?;
    let source = source.cloned();
    let bbl = project.is_cli_bbl_3mf();
    let followed = !bbl;
    let actions = crate::args::ProjectActionArgs {
        load_custom_gcodes: None,
        skip_modified_gcodes: args.skip_modified_gcodes,
        normative_check: true,
        downward_check: false,
        downward_settings: None,
    };
    let request = SavedExport {
        input: Path::new(""),
        followed,
        report: args.report,
        allow_newer_file: false,
        load_settings: None,
        load_filaments: None,
        datadir: args.datadir,
        actions: &actions,
        uptodate: args.uptodate,
        uptodate_settings: args.uptodate_settings,
        uptodate_filaments: args.uptodate_filaments,
        enable_timelapse: args.enable_timelapse,
        overrides: presets.overrides,
        transforms: &[],
        selection: args.selection,
    };
    let (refresh, catalog) = load_for_explicit_export(
        bbl,
        &request,
        (source.as_ref(), bbl),
        presets,
        Some(diagnostics),
    )?;
    let upward = crate::compatible_machine::export_upward(source.as_ref(), refresh.as_ref())?;
    diagnostics.project_vendors(
        source.as_ref().filter(|_| bbl),
        (presets.settings, presets.filaments, presets.loaded_sources),
        (refresh.as_ref(), catalog.as_ref(), args.uptodate),
        None,
    );
    let plate = args
        .selection
        .and_then(|selection| u32::try_from(selection).ok())
        .filter(|&plate| plate > 0);
    let mut refreshed = project
        .into_refreshed_project_with_plate(
            presets,
            refresh.as_ref(),
            catalog.as_ref(),
            (args.uptodate, args.enable_timelapse, plate),
        )
        .map_err(|error| match error {
            ares_core::SliceError::MixedFilamentInvalid { .. } => {
                diagnostics.project_slice_error(None, 0, &error);
                crate::failure::mixed_filament_load_failure(error, args.report, upward.clone())
            }
            ares_core::SliceError::MachineSwitchDefaultProcess { .. } => {
                preset_stage_failure(error, diagnostics, args.report)
                    .with_upward_report(upward.clone())
            }
            error if is_preset_stage_error(&error) => {
                preset_stage_failure(error, diagnostics, args.report)
            }
            error => {
                crate::preset_sources::log_preset_option_failure(&error, Some(diagnostics));
                slice_error_to_failure(
                    error,
                    args.report,
                    #[cfg(target_os = "linux")]
                    0,
                )
                .with_upward_report(upward.clone())
            }
        })?;
    for event in refreshed.take_saved_project_load_events() {
        diagnostics.saved_project_diagnostic(event);
    }
    Ok((refreshed, upward))
}

pub(crate) fn load_for_explicit_saved(
    request: &SavedExport<'_>,
    source: Option<&UpwardMachineSource>,
    presets: &LoadSettingsRequest<'_>,
    log: Option<&mut DiagnosticLog>,
) -> Result<Option<NativeRefreshPresets>, CliFailure> {
    let Some(source) = source else {
        return Ok(None);
    };
    let inputs = RefreshInputs {
        datadir: request.datadir,
        resources_dir: None,
        settings: None,
        filaments: None,
        #[cfg(target_os = "linux")]
        output: request.report,
    };
    load(&inputs, source, &replacement_mask(presets.filaments), log).map(Some)
}

/// The plain saved route complement-fills machine/process from the installed
/// catalog for every family (`OrcaSlicer.cpp:3197-3200`); the filament catalog
/// application keeps its own gate in core.
pub(crate) fn load_for_saved_export(
    args: &SavedExport<'_>,
    (source, cli_bbl_3mf): (Option<&UpwardMachineSource>, bool),
    presets: &LoadSettingsRequest<'_>,
    log: Option<&mut DiagnosticLog>,
) -> Result<(Option<NativeRefreshPresets>, Option<PresetCatalogHandle>), CliFailure> {
    // CLI:2539,2793: a later input keeps the refresh files and filament slots unread.
    if !cli_bbl_3mf || (!args.uptodate && !args.actions.skip_modified_gcodes) {
        if !presets.filaments.is_empty() {
            // OrcaSlicer.cpp:2789-2814 refreshes the unloaded BBL filament
            // slots even without --uptodate when explicit filaments replace
            // some slots; the resolver miss keeps the project slot. The machine and
            // process values are completed after a later input too (:3197-3200).
            let Some(source) = source else {
                return Ok((None, None));
            };
            let resources = crate::installed_resources::resolve(None)?;
            let catalog = crate::project_presets::load_system_catalog(
                &resources,
                args.datadir,
                Some(source),
            )?;
            return Ok((
                Some(NativeRefreshPresets {
                    system_catalog: Some(catalog),
                    replaced_filaments: if cli_bbl_3mf {
                        replacement_mask(presets.filaments)
                    } else {
                        vec![true; source.system_filaments().len()]
                    },
                    ..Default::default()
                }),
                None,
            ));
        }
        let catalog = if presets.settings.is_empty() && presets.filaments.is_empty() {
            let resources = crate::installed_resources::resolve(None)?;
            Some(crate::project_presets::load_system_catalog(
                &resources,
                args.datadir,
                source,
            )?)
        } else {
            None
        };
        return Ok((None, catalog));
    }
    let Some(source) = source else {
        return Ok((None, None));
    };
    let filaments = presets.filaments;
    let inputs = RefreshInputs {
        datadir: args.datadir,
        resources_dir: None,
        settings: args.uptodate_settings.filter(|_| args.uptodate),
        filaments: args
            .uptodate_filaments
            .filter(|_| args.uptodate && filaments.is_empty()),
        #[cfg(target_os = "linux")]
        output: args.report,
    };
    let refresh = load(&inputs, source, &replacement_mask(filaments), log)?;
    Ok((Some(refresh), None))
}

pub(crate) fn load_for_explicit_export(
    bbl: bool,
    request: &SavedExport<'_>,
    (source, cli_bbl_3mf): (Option<&UpwardMachineSource>, bool),
    presets: &LoadSettingsRequest<'_>,
    log: Option<&mut DiagnosticLog>,
) -> Result<(Option<NativeRefreshPresets>, Option<PresetCatalogHandle>), CliFailure> {
    if bbl && cli_bbl_3mf && !request.uptodate && presets.filaments.is_empty() {
        return Ok((
            load_for_explicit_saved(request, source, presets, log)?,
            None,
        ));
    }
    // OrcaSlicer.cpp:1740,2793,3167-3200: a followed BBL 3MF skips filament
    // refresh but still fills retained system printer/process defaults.
    if bbl && !cli_bbl_3mf {
        let resources = crate::installed_resources::resolve(None)?;
        let catalog =
            crate::project_presets::load_system_catalog(&resources, request.datadir, source)?;
        return Ok((None, Some(catalog)));
    }
    load_for_saved_export(request, (source, cli_bbl_3mf), presets, log)
}

/// Loads and logs the presets of an unsliced project (`OrcaSlicer.cpp:2434-3270`).
pub(crate) fn load_whole_project(
    args: &mut DirectSliceArgs,
    (bbl, source): (bool, Option<&UpwardMachineSource>),
    presets: &LoadSettingsRequest<'_>,
    report: &Path,
) -> Result<(Option<NativeRefreshPresets>, Option<PresetCatalogHandle>), CliFailure> {
    let mut log = std::mem::replace(&mut args.diagnostics, DiagnosticLog::silent());
    let request = saved_export(args, report, presets.overrides);
    let explicit = !presets.settings.is_empty() || !presets.filaments.is_empty();
    let cli_bbl_3mf = args.inputs.len() == 1;
    let source = source.filter(|_| cli_bbl_3mf);
    let loaded = if bbl && cli_bbl_3mf && !args.uptodate && explicit {
        load_for_explicit_saved(&request, source, presets, Some(&mut log))
            .map(|refresh| (refresh, None))
    } else {
        load_for_saved_export(&request, (source, cli_bbl_3mf), presets, Some(&mut log))
    };
    args.diagnostics = log;
    let (refresh, catalog) = loaded?;
    args.diagnostics.project_vendors(
        source,
        (presets.settings, presets.filaments, presets.loaded_sources),
        (refresh.as_ref(), catalog.as_ref(), args.uptodate),
        None,
    );
    Ok((refresh, catalog))
}
