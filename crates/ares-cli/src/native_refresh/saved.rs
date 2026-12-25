use std::path::Path;

use ares_core::{
    CliPresetProject, LoadSettingsRequest, NativeRefreshPresets, PresetCatalogHandle, Project,
    UpwardMachineSource,
};

use crate::{
    diagnostics::DiagnosticLog,
    failure::{CliFailure, is_preset_stage_error, preset_stage_failure, slice_error_to_failure},
    settings_export::SavedExport,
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
    let actions = crate::args::ProjectActionArgs {
        load_custom_gcodes: None,
        skip_modified_gcodes: args.skip_modified_gcodes,
        normative_check: true,
        downward_check: false,
        downward_settings: None,
    };
    let request = SavedExport {
        input: Path::new(""),
        followed: !project.is_cli_bbl_3mf(),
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
    };
    let (refresh, catalog) = load_for_explicit_export(
        project.is_bbl_family_3mf(),
        &request,
        (source, project.is_cli_bbl_3mf()),
        presets,
        Some(diagnostics),
    )?;
    let upward = crate::compatible_machine::export_upward(source, refresh.as_ref())?;
    diagnostics.project_vendors(
        source,
        (presets.settings, presets.filaments, presets.loaded_sources),
        (refresh.as_ref(), catalog.as_ref()),
        None,
    );
    let refreshed = project
        .into_refreshed_project(
            presets,
            refresh.as_ref(),
            catalog.as_ref(),
            (args.uptodate, args.enable_timelapse),
        )
        .map_err(|error| {
            if is_preset_stage_error(&error) {
                preset_stage_failure(error, diagnostics, args.report)
            } else {
                crate::preset_sources::log_preset_option_failure(&error, Some(diagnostics));
                slice_error_to_failure(
                    error,
                    args.report,
                    #[cfg(target_os = "linux")]
                    0,
                )
            }
        })?;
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
