use ares_core::{
    LoadSettingsRequest, NativeRefreshPresets, PresetCatalogHandle, UpwardMachineSource,
};

use crate::{diagnostics::DiagnosticLog, failure::CliFailure, settings_export::SavedExport};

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
