use std::io;
use std::path::Path;

use ares_core::{CliPresetProject, UpwardMachineInput, UpwardMachineSource};

use crate::{
    args::DirectSliceArgs,
    diagnostics::DiagnosticLog,
    failure::{CliFailure, slice_error_to_failure},
    native_refresh,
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
    pub(super) fn invalid_plate(
        &self,
        diagnostics: &mut DiagnosticLog,
        ((selection, total), repetitions): ((i32, usize), bool),
        output: &Path,
    ) -> Result<Vec<String>, CliFailure> {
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
                (refresh.as_deref(), catalog.as_deref()),
                None,
            );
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
    ) -> Result<Vec<ares_core::DownwardMachine>, CliFailure> {
        let identity = project.saved_printer_identity();
        match crate::downward::load(&args.project_actions, output, (identity.as_ref(), None)) {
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

pub(super) fn take_diagnostics(args: &mut DirectSliceArgs) -> DiagnosticLog {
    std::mem::replace(&mut args.diagnostics, DiagnosticLog::silent())
}

pub(super) fn load<'a>(
    project: &mut CliPresetProject,
    args: &DirectSliceArgs,
    files: (Option<&'a [String]>, Option<&'a [String]>),
    #[cfg(target_os = "linux")] output: &Path,
    log: Option<&mut DiagnosticLog>,
) -> Result<ProjectPresets<'a>, CliFailure> {
    Ok(match files {
        (None, None) => {
            let source = project
                .take_upward_source()
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;
            let refresh = if args.uptodate {
                source
                    .as_ref()
                    .map(|source| {
                        native_refresh::load_for_project(
                            native_refresh::RefreshInputs {
                                datadir: args.datadir.as_deref(),
                                resources_dir: None,
                                settings: args.uptodate_settings.as_deref(),
                                filaments: args.uptodate_filaments.as_deref(),
                                #[cfg(target_os = "linux")]
                                output,
                            },
                            source,
                            log,
                        )
                    })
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
                    args.datadir.as_deref(),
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
