use std::{path::Path, sync::Arc};

use ares_core::{CliModel, CliPresetProject, Project, SliceError};

use super::{LoadedInput, open_3mf_failure};
use crate::{
    CliFailure,
    args::DirectSliceArgs,
    failure::{mixed_filament_load_failure, preset_stage_failure},
    native_refresh,
    preset_sources::{ExportPresets, as_load_settings_files},
};

pub(in crate::first_3mf) fn take_first_model(
    project: Option<CliPresetProject>,
    input: LoadedInput,
    args: &mut DirectSliceArgs,
    report: &Path,
    presets: Option<&ExportPresets>,
) -> Result<CliModel, CliFailure> {
    let opened = match project {
        Some(opened) => opened,
        None if input.model.is_none()
            && crate::input_extension(&input.path).as_deref() == Some("3mf") =>
        {
            CliPresetProject::open_3mf(
                Arc::clone(&input.bytes),
                args.allow_newer_file,
                &input.filename,
            )
            .map_err(|error| {
                open_3mf_failure(
                    error,
                    (&input.path, report, &input.filename),
                    (&input.bytes, false),
                )
            })?
        }
        None => return input.into_model(report),
    };
    let plain = opened.is_plain_3mf();
    let project = take_first_project(opened, &input.path, args, report, presets)?;
    Ok(if plain {
        CliModel::plain_from_project(project, &input.filename)
    } else {
        CliModel::Saved(Box::new(project))
    })
}

/// Compose or open the admitted first 3MF after preset files and optional
/// `--uptodate` refresh (`OrcaSlicer.cpp:2539-3005,4228-4242`).
fn take_first_project(
    mut project: CliPresetProject,
    first_path: &Path,
    args: &mut DirectSliceArgs,
    report: &Path,
    presets: Option<&ExportPresets>,
) -> Result<Project, CliFailure> {
    if args.inputs.len() > 1 {
        project.followed_by_input();
    }
    let plain = project.is_plain_3mf();
    let refresh = if !plain && project.is_cli_bbl_3mf() {
        load_first_refresh(&mut project, args, report, presets)?
    } else {
        None
    };
    let upward = crate::compatible_machine::project_upward(&project, refresh.as_ref())?;
    let plate = args
        .selection
        .and_then(|selection| u32::try_from(selection).ok())
        .filter(|&plate| plate > 0);
    let loaded = match presets.filter(|_| !plain) {
        Some(presets) => {
            let settings = as_load_settings_files(&presets.settings);
            let filaments = as_load_settings_files(&presets.filaments);
            let request = presets.request(&settings, &filaments, &args.print_overrides);
            project
                .into_refreshed_project_with_plate(
                    &request,
                    refresh.as_ref(),
                    None,
                    (args.uptodate, args.enable_timelapse, plate),
                )
                .map(Some)
        }
        None if !plain && project.is_bbl_family_3mf() => {
            let catalog = if refresh.is_none() {
                let source = project
                    .upward_source()
                    .map_err(|error| preset_stage_failure(error, &mut args.diagnostics, report))?;
                let resources = crate::installed_resources::resolve(None)?;
                Some(crate::project_presets::load_system_catalog(
                    &resources,
                    args.datadir.as_deref(),
                    source,
                )?)
            } else {
                None
            };
            let request = ares_core::LoadSettingsRequest {
                settings: &[],
                filaments: &[],
                loaded_sources: None,
                overrides: &args.print_overrides,
            };
            project
                .into_refreshed_project_with_plate(
                    &request,
                    refresh.as_ref(),
                    catalog.as_ref(),
                    (args.uptodate, args.enable_timelapse, plate),
                )
                .map(Some)
        }
        None => {
            if let Err(error) = project.check_mixed_filament_load() {
                return Err(mixed_filament_load_failure(error, report, upward));
            }
            project.into_project()
        }
    };
    loaded
        .map_err(|error| match error {
            SliceError::MixedFilamentInvalid { .. } => {
                mixed_filament_load_failure(error, report, upward)
            }
            SliceError::MachineSwitchDefaultProcess { .. } => {
                preset_stage_failure(error, &mut args.diagnostics, report)
                    .with_upward_report(upward)
            }
            error => preset_stage_failure(error, &mut args.diagnostics, report),
        })?
        .ok_or_else(|| {
            CliFailure::invalid_model_input(
                first_path,
                #[cfg(target_os = "linux")]
                report,
            )
        })
}

fn load_first_refresh(
    project: &mut CliPresetProject,
    args: &mut DirectSliceArgs,
    report: &Path,
    presets: Option<&ExportPresets>,
) -> Result<Option<ares_core::NativeRefreshPresets>, CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = report;
    if let Some(presets) = presets {
        let settings = as_load_settings_files(&presets.settings);
        let filaments = as_load_settings_files(&presets.filaments);
        let refresh_settings = args
            .uptodate
            .then_some(args.uptodate_settings.as_deref().unwrap_or_default());
        let (refresh, _) = native_refresh::load_for_replacement(
            native_refresh::RefreshInputs {
                datadir: args.datadir.as_deref(),
                resources_dir: None,
                settings: refresh_settings,
                filaments: None,
                #[cfg(target_os = "linux")]
                output: report,
            },
            project,
            (&settings, &filaments, &presets.sources),
            Some(&mut args.diagnostics),
        )?;
        return Ok(refresh);
    }
    if !args.uptodate {
        return Ok(None);
    }
    let Some(source) = project.upward_source().map_err(std::io::Error::other)? else {
        return Ok(None);
    };
    native_refresh::load_for_project(
        native_refresh::RefreshInputs {
            datadir: args.datadir.as_deref(),
            resources_dir: None,
            settings: args.uptodate_settings.as_deref(),
            filaments: args.uptodate_filaments.as_deref(),
            #[cfg(target_os = "linux")]
            output: report,
        },
        source,
        Some(&mut args.diagnostics),
    )
    .map(Some)
}
