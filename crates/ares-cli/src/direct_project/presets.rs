use std::io;
use std::path::Path;

use ares_core::{
    CliPresetProject, LoadSettingsRequest, SliceError, UpwardMachineInput, UpwardMachineSource,
};

use crate::{
    args::DirectSliceArgs,
    diagnostics::DiagnosticLog,
    failure::{
        CliFailure, mixed_filament_load_failure, preset_stage_failure, slice_error_to_failure,
    },
    native_refresh,
    preset_sources::{ExportPresets, PresetReadContext, as_load_settings_files},
};

pub(super) enum ProjectPresets<'a> {
    Replace(&'a [String], Option<&'a [String]>),
    Saved {
        source: Option<UpwardMachineSource>,
        machine: Option<Vec<u8>>,
        catalog: Option<Box<ares_core::PresetCatalogHandle>>,
        refresh: Option<Box<ares_core::NativeRefreshPresets>>,
    },
}

impl ProjectPresets<'_> {
    fn log_vendors(&self, diagnostics: &mut DiagnosticLog, uptodate: bool) {
        if let Self::Saved {
            source,
            catalog,
            refresh,
            ..
        } = self
        {
            diagnostics.project_vendors(
                source.as_ref(),
                (&[], &[], None),
                (refresh.as_deref(), catalog.as_deref(), uptodate),
                None,
            );
        }
    }

    pub(super) fn invalid_plate(
        &self,
        project: Option<(&CliPresetProject, &ares_core::ConfigOverrides)>,
        diagnostics: &mut DiagnosticLog,
        ((selection, total), repetitions): ((i32, usize), bool),
        output: &Path,
    ) -> Result<Vec<String>, CliFailure> {
        if let Some((project, overrides)) = project {
            diagnostics.saved_project_load_diagnostics(project, overrides);
        }
        let upward_report = self.upward_report(output)?;
        if repetitions {
            diagnostics.repetitions_invalid_plate(selection, total);
        } else {
            diagnostics.invalid_plate_selection(selection, total);
        }
        Ok(upward_report)
    }

    fn upward_report(&self, output: &Path) -> Result<Vec<String>, CliFailure> {
        let Self::Saved {
            source,
            machine,
            refresh,
            ..
        } = self
        else {
            return Ok(Vec::new());
        };
        let Some(source) = source.as_ref() else {
            return Ok(Vec::new());
        };
        let input = match refresh.as_deref() {
            Some(refresh) => UpwardMachineInput::RetainedRefresh(refresh),
            None => UpwardMachineInput::FetchOriginal(machine.as_deref()),
        };
        select_upward_report(source, input, output)
    }

    pub(super) fn downward_targets(
        &self,
        project: &CliPresetProject,
        (args, output): (&DirectSliceArgs, &Path),
        warnings: &mut crate::PositionalWarnings,
    ) -> Result<Vec<ares_core::DownwardMachine>, CliFailure> {
        let identity = project.saved_printer_identity();
        match crate::downward::load(
            &args.project_actions,
            output,
            (identity.as_ref(), None),
            warnings,
        ) {
            Ok(targets) => Ok(targets),
            Err(failure) => {
                let upward = match self {
                    Self::Saved { .. } => self.upward_report(output)?,
                    Self::Replace(..) => replacement_upward(project)?,
                };
                Err(failure.with_upward_report(upward))
            }
        }
    }
}

fn replacement_upward(project: &CliPresetProject) -> Result<Vec<String>, CliFailure> {
    let source = project
        .upward_source()
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;
    crate::compatible_machine::export_upward(source, None)
}

fn select_upward_report(
    source: &UpwardMachineSource,
    input: UpwardMachineInput<'_>,
    output: &Path,
) -> Result<Vec<String>, CliFailure> {
    source.select(input).map_err(|error| {
        slice_error_to_failure(
            error,
            output,
            #[cfg(target_os = "linux")]
            0,
        )
    })
}

pub(super) fn load<'a>(
    project: &mut CliPresetProject,
    (uptodate, inputs): (bool, native_refresh::RefreshInputs<'_>),
    files: (Option<&'a [String]>, Option<&'a [String]>),
    log: &mut DiagnosticLog,
) -> Result<ProjectPresets<'a>, CliFailure> {
    Ok(match files {
        (None, None) => {
            let source = project
                .take_upward_source()
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;
            let datadir = inputs.datadir;
            let refresh = if uptodate {
                source
                    .as_ref()
                    .map(|source| native_refresh::load_for_project(inputs, source, Some(log)))
                    .transpose()?
            } else {
                None
            };
            if let Some(refresh) = refresh {
                ProjectPresets::Saved {
                    source,
                    machine: None,
                    catalog: None,
                    refresh: Some(Box::new(refresh)),
                }
            } else {
                let resources = crate::installed_resources::resolve(None)?;
                let machine =
                    crate::compatible_machine::read_machine_full(source.as_ref(), &resources)?;
                let catalog = crate::project_presets::retained_printer_catalog(
                    &resources,
                    datadir,
                    source.as_ref(),
                    false,
                )?;
                ProjectPresets::Saved {
                    source,
                    machine,
                    catalog: catalog.map(Box::new),
                    refresh: None,
                }
            }
        }
        (settings, filaments) => ProjectPresets::Replace(settings.unwrap_or_default(), filaments),
    })
}

/// `OrcaSlicer.cpp:2280-3005,4228-4242` run before `:5291-5299` plate selection.
pub(super) fn admit_invalid_plate(
    (mut project, presets): (CliPresetProject, ProjectPresets<'_>),
    refresh: (bool, native_refresh::RefreshInputs<'_>),
    files: (Option<&[String]>, Option<&[String]>),
    ((diagnostics, output, overrides, refresh_settings), orientation): (
        (
            &mut DiagnosticLog,
            &Path,
            &ares_core::ConfigOverrides,
            Option<&str>,
        ),
        Option<ares_core::OrientationDiagnostic<'_>>,
    ),
    (invalid, repetitions): ((i32, usize), bool),
) -> Result<Vec<String>, CliFailure> {
    let uptodate = refresh.0;
    let datadir = refresh.1.datadir;
    let orient_error = |error: SliceError, upward: Vec<String>| {
        let mut failure = slice_error_to_failure(
            error,
            output,
            #[cfg(target_os = "linux")]
            0,
        );
        if !upward.is_empty() {
            failure = failure.with_upward_report(upward);
        }
        failure
    };
    if files == (None, None) {
        presets.log_vendors(diagnostics, uptodate);
        diagnostics.saved_project_load_diagnostics(&project, overrides);
        let candidate = match check_embedded(project, &presets, (overrides, uptodate)) {
            Ok(project) => project,
            Err(error) => {
                let upward = presets.upward_report(output)?;
                return Err(match error {
                    SliceError::MixedFilamentInvalid { .. } => {
                        mixed_filament_load_failure(error, output, upward)
                    }
                    error => orient_error(error, upward),
                });
            }
        };
        if let Some(diagnostic) = orientation
            && let Some(mut project) = candidate
        {
            let upward = presets.upward_report(output)?;
            project
                .apply_cli_orientation(Some(diagnostic))
                .map_err(|error| orient_error(error, upward))?;
        }
        return presets.invalid_plate(None, diagnostics, (invalid, repetitions), output);
    }
    let loaded = {
        let mut ctx = PresetReadContext::new(datadir, output, Some(diagnostics), None);
        ExportPresets::load(
            datadir,
            files.0.unwrap_or_default(),
            files.1.unwrap_or_default(),
            &mut ctx,
        )?
    };
    loaded.validate(output)?;
    let settings = as_load_settings_files(&loaded.settings);
    let filaments = as_load_settings_files(&loaded.filaments);
    let (native_refresh, uptodate) = if project.is_cli_bbl_3mf() {
        native_refresh::load_for_replacement(
            native_refresh::RefreshInputs {
                datadir,
                resources_dir: None,
                settings: refresh_settings,
                filaments: None,
                #[cfg(target_os = "linux")]
                output,
            },
            &mut project,
            (&settings, &filaments, &loaded.sources),
            Some(diagnostics),
        )?
    } else {
        (None, false)
    };
    let upward = crate::compatible_machine::project_upward(&project, native_refresh.as_ref())?;
    let request = loaded.request(&settings, &filaments, overrides);
    let mut refreshed = match project.into_refreshed_project(
        &request,
        native_refresh.as_ref(),
        None,
        (uptodate, false),
    ) {
        Ok(project) => project,
        Err(error) => {
            return Err(match error {
                ares_core::SliceError::MixedFilamentInvalid { .. } => {
                    mixed_filament_load_failure(error, output, upward)
                }
                ares_core::SliceError::MachineSwitchDefaultProcess { .. } => {
                    preset_stage_failure(error, diagnostics, output).with_upward_report(upward)
                }
                error => preset_stage_failure(error, diagnostics, output),
            });
        }
    };
    for event in refreshed.take_saved_project_load_events() {
        diagnostics.saved_project_diagnostic(event);
    }
    if let Some(diagnostic) = orientation {
        refreshed
            .apply_cli_orientation(Some(diagnostic))
            .map_err(|error| orient_error(error, upward))?;
    }
    let presets = ProjectPresets::Replace(files.0.unwrap_or_default(), files.1);
    presets.invalid_plate(None, diagnostics, (invalid, repetitions), output)
}

/// The mixed-slot and value checks of a project without preset files, after its `--uptodate` refresh.
fn check_embedded(
    project: CliPresetProject,
    presets: &ProjectPresets<'_>,
    (overrides, uptodate): (&ares_core::ConfigOverrides, bool),
) -> Result<Option<ares_core::Project>, SliceError> {
    if let ProjectPresets::Saved {
        refresh: Some(refresh),
        ..
    } = presets
    {
        let request = LoadSettingsRequest {
            settings: &[],
            filaments: &[],
            loaded_sources: None,
            overrides,
        };
        return project
            .into_refreshed_project(&request, Some(refresh), None, (uptodate, false))
            .map(Some);
    }
    project.check_mixed_filament_load()?;
    if let Some(loaded) = project.project() {
        loaded.validate_loaded_config()?;
    }
    project.into_project()
}
