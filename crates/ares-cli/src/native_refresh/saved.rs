use std::path::Path;

use ares_core::{
    LoadSettingsRequest, NativeRefreshPresets, PresetCatalogHandle, UpwardMachineSource,
};

use crate::{
    args::DirectSliceArgs,
    diagnostics::DiagnosticLog,
    failure::CliFailure,
    settings_export::{SavedExport, saved_export},
};

use super::{RefreshInputs, load, replacement_mask};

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
    source: Option<&UpwardMachineSource>,
    presets: &LoadSettingsRequest<'_>,
    log: Option<&mut DiagnosticLog>,
) -> Result<(Option<NativeRefreshPresets>, Option<PresetCatalogHandle>), CliFailure> {
    if !args.uptodate && !args.actions.skip_modified_gcodes {
        if !presets.filaments.is_empty() {
            // OrcaSlicer.cpp:2789-2814 refreshes the unloaded BBL filament
            // slots even without --uptodate when explicit filaments replace
            // some slots; the resolver miss keeps the project slot.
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
                    replaced_filaments: replacement_mask(presets.filaments),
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
    source: Option<&UpwardMachineSource>,
    presets: &LoadSettingsRequest<'_>,
    log: Option<&mut DiagnosticLog>,
) -> Result<(Option<NativeRefreshPresets>, Option<PresetCatalogHandle>), CliFailure> {
    if bbl && !request.uptodate && presets.filaments.is_empty() {
        return Ok((
            load_for_explicit_saved(request, source, presets, log)?,
            None,
        ));
    }
    load_for_saved_export(request, source, presets, log)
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
    let loaded = if bbl && !args.uptodate && explicit {
        load_for_explicit_saved(&request, source, presets, Some(&mut log))
            .map(|refresh| (refresh, None))
    } else {
        load_for_saved_export(&request, source, presets, Some(&mut log))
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
