use std::io;
#[cfg(target_os = "linux")]
use std::path::Path;

use ares_core::{CliPresetProject, UpwardMachineSource};

use crate::{args::DirectSliceArgs, failure::CliFailure, native_refresh};

pub(super) enum ProjectPresets<'a> {
    Replace(&'a [String], Option<&'a [String]>),
    Saved {
        source: Option<UpwardMachineSource>,
        machine: Option<Vec<u8>>,
        catalog: Option<Box<ares_core::PresetCatalogHandle>>,
        refresh: Option<Box<ares_core::NativeRefreshPresets>>,
    },
}

pub(super) fn load<'a>(
    project: &mut CliPresetProject<'_>,
    args: &DirectSliceArgs,
    files: (Option<&'a [String]>, Option<&'a [String]>),
    #[cfg(target_os = "linux")] output: &Path,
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
