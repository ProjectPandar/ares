use std::io;

use ares_core::CliPresetProject;

use super::{SavedExport, settings_export_failure};
use crate::{
    diagnostics::DiagnosticLog,
    failure::CliFailure,
    preset_sources::{ExportPresets, as_load_settings_files},
};

pub(super) fn export_explicit(
    mut project: CliPresetProject,
    request: &SavedExport<'_>,
    mut log: Option<&mut DiagnosticLog>,
    warnings: &mut crate::PositionalWarnings,
) -> Result<Vec<u8>, CliFailure> {
    let mut ctx = crate::preset_sources::PresetReadContext::new(
        request.datadir,
        request.report,
        log.as_deref_mut(),
        Some(warnings),
    );
    let files = ExportPresets::load(
        request.datadir,
        request.load_settings.as_deref().unwrap_or_default(),
        request.load_filaments.as_deref().unwrap_or_default(),
        &mut ctx,
    )?;
    let settings = as_load_settings_files(&files.settings);
    let filaments = as_load_settings_files(&files.filaments);
    if let Some(log) = log.as_deref_mut() {
        log.bed_default_warning(
            request.overrides,
            project.bed_default_applies(request.overrides),
            crate::preset_sources::has_named_machine(&settings, &files.sources),
        );
    }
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
    if let Some(log) = &mut log {
        let files = (&settings[..], &filaments[..], Some(&files.sources));
        let refresh = (refresh.as_ref(), catalog.as_ref(), request.uptodate);
        log.project_vendors(source, files, refresh, None);
    }
    if project.is_cli_bbl_3mf() {
        crate::compatible_machine::prepare_replacement_upward(
            &mut project,
            None,
            refresh.as_ref(),
        )?;
    }
    let upward = crate::compatible_machine::project_upward(&project, refresh.as_ref())?;
    let (json, events) = project
        .export_settings_with_load_settings(
            (&load_request, request.overrides),
            request.enable_timelapse,
            (refresh.as_ref(), catalog.as_ref()),
            (request.uptodate, request.actions.skip_modified_gcodes),
        )
        .map_err(|error| {
            crate::preset_sources::log_preset_option_failure(&error, log.as_deref_mut());
            settings_export_failure(error, request, log.as_deref_mut(), upward)
        })?;
    if let Some(log) = &mut log {
        for event in events {
            log.saved_project_diagnostic(event);
        }
    }
    Ok(json)
}
