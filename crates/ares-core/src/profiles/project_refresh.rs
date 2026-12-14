mod defaults;
pub(super) use defaults::default_preset_fields;
pub(crate) use defaults::preset_owns_option;
pub(super) mod filament;
pub(crate) use filament::loaded_filament_ordinary_values;
pub(in crate::profiles) mod keys;
mod lookup;
use lookup::PresetLookup;
pub(super) mod preset;
pub(in crate::profiles) use filament::{dev_key, is_vector};
pub(crate) use preset::connection as is_connection_option;

pub(crate) use filament::{dev_key as is_filament_dev_key, set_filament_dev_options};
pub(crate) use keys::{
    default_value as filament_preset_default_value, full_config_value,
    is_filament_extruder_override_key,
};
mod native;
pub use native::{NativeRefreshFile, NativeRefreshPresets};
mod retained_defaults;
mod selection;
pub(crate) use retained_defaults::{RetainedConnectionFields, apply_retained_preset_defaults};
pub(super) use selection::selection;

use super::{Placement, ProfileKind, catalog::Catalog, project_selection::LoadedCatalog};
use crate::{
    ConfigOverrides, Project, ProjectSettings, SliceError,
    project::raw_settings::ProjectSettingsRaw,
};

/// The presets the plater selected when it opened a project: `PresetBundle`'s state after
/// `load_config_model`, which every later slice reads (`full_config`, Plater.cpp:11438-11442).
pub(crate) struct OpenedSelection {
    raw: ProjectSettingsRaw,
    selection: super::PresetSelection,
    retained_thumbnails: bool,
}

/// PresetBundle::load_config_model (Plater.cpp:9622) selects presets at open.
pub(crate) fn select_imported_project_presets(
    project: &mut Project,
    filename: &str,
    catalog_json: &str,
    file_version: &str,
) -> Result<OpenedSelection, SliceError> {
    let catalog = super::project_selection::loaded_catalog(catalog_json)?;
    let (raw, selection, retained_thumbnails) = super::project_selection::refresh(
        &catalog,
        project,
        &project.documents().project_settings_raw,
        filename,
        Some(file_version),
    )?;
    let opened = OpenedSelection {
        raw,
        selection,
        retained_thumbnails,
    };
    opened.apply(project, &ConfigOverrides::default())?;
    Ok(opened)
}

impl OpenedSelection {
    fn apply(&self, project: &mut Project, overrides: &ConfigOverrides) -> Result<(), SliceError> {
        project.apply_project_preset_selection(
            self.raw.clone(),
            self.selection.clone(),
            overrides,
            self.retained_thumbnails,
        )
    }
}

#[derive(Clone, Copy)]
pub(crate) enum ProjectPresetPolicy {
    Cli { uptodate: bool },
    Always,
}

#[derive(Clone, Copy)]
pub(super) enum RefreshSource<'a> {
    Catalog {
        catalog: &'a LoadedCatalog,
        skip_modified_gcodes: bool,
    },
    Direct {
        catalog: &'a Catalog,
        skip_modified_gcodes: bool,
    },
    Native {
        presets: &'a NativeRefreshPresets,
        skip_modified_gcodes: bool,
        slice_plate: Option<u32>,
        enable_timelapse: bool,
    },
}

#[derive(Clone, Copy)]
pub(crate) struct ProjectPresetRefresh<'a> {
    pub(super) source: RefreshSource<'a>,
    pub(super) policy: ProjectPresetPolicy,
    pub(super) filename: &'a str,
    pub(super) placement: Placement,
    /// The plater's selection at open, which an `Always` slice applies instead of selecting.
    pub(super) opened: Option<&'a OpenedSelection>,
    /// Machine/process complement fill only (`OrcaSlicer.cpp:3167-3200`).
    pub(super) machine_process_only: bool,
}

pub(in crate::profiles) use preset::{direct_refresh, direct_refresh_filaments};

impl<'a> ProjectPresetRefresh<'a> {
    pub(crate) fn with_opened(self, opened: Option<&'a OpenedSelection>) -> Self {
        Self { opened, ..self }
    }

    pub(crate) fn native(presets: &'a NativeRefreshPresets, skip_modified_gcodes: bool) -> Self {
        Self::native_refresh(presets, skip_modified_gcodes, None, false)
    }

    pub(crate) fn native_cli_slice(
        presets: &'a NativeRefreshPresets,
        skip_modified_gcodes: bool,
        plate: Option<u32>,
        enable_timelapse: bool,
    ) -> Self {
        Self::native_refresh(
            presets,
            skip_modified_gcodes,
            Some(plate.unwrap_or(0)),
            enable_timelapse,
        )
    }

    fn native_refresh(
        presets: &'a NativeRefreshPresets,
        skip_modified_gcodes: bool,
        slice_plate: Option<u32>,
        enable_timelapse: bool,
    ) -> Self {
        Self {
            source: RefreshSource::Native {
                presets,
                skip_modified_gcodes,
                slice_plate,
                enable_timelapse,
            },
            policy: ProjectPresetPolicy::Cli { uptodate: true },
            filename: "",
            placement: Placement::None,
            opened: None,
            machine_process_only: false,
        }
    }

    /// Plain saved-route complement fill from an installed catalog.
    pub(in crate::profiles) fn catalog_machine_process(catalog: &'a Catalog) -> Self {
        Self {
            source: RefreshSource::Direct {
                catalog,
                skip_modified_gcodes: false,
            },
            policy: ProjectPresetPolicy::Cli { uptodate: false },
            filename: "",
            placement: Placement::None,
            opened: None,
            machine_process_only: true,
        }
    }

    pub(crate) fn with_skip_modified_gcodes(mut self, enabled: bool) -> Self {
        if matches!(self.policy, ProjectPresetPolicy::Cli { .. }) {
            match &mut self.source {
                RefreshSource::Catalog {
                    skip_modified_gcodes,
                    ..
                }
                | RefreshSource::Direct {
                    skip_modified_gcodes,
                    ..
                }
                | RefreshSource::Native {
                    skip_modified_gcodes,
                    ..
                } => *skip_modified_gcodes = enabled,
            }
        }
        self
    }

    pub(crate) fn is_native(self) -> bool {
        matches!(self.source, RefreshSource::Native { .. })
    }

    fn lookup(self) -> PresetLookup<'a> {
        match self.source {
            RefreshSource::Catalog {
                catalog,
                skip_modified_gcodes,
            } => PresetLookup::Catalog {
                catalog: &catalog.catalog,
                skip_modified_gcodes,
            },
            RefreshSource::Direct {
                catalog,
                skip_modified_gcodes,
            } => PresetLookup::Catalog {
                catalog,
                skip_modified_gcodes,
            },
            RefreshSource::Native {
                presets,
                skip_modified_gcodes,
                ..
            } => PresetLookup::Native {
                presets,
                skip_modified_gcodes,
            },
        }
    }

    /// The plater's selection when it opens a project (`Plater.cpp:9622`), not a CLI path.
    pub(crate) fn is_plater(self) -> bool {
        matches!(self.policy, ProjectPresetPolicy::Always)
    }

    pub(crate) fn retained(
        self,
        raw: &ProjectSettingsRaw,
        selected: &ProjectSettings,
    ) -> Result<ProjectSettingsRaw, SliceError> {
        let uptodate = match self.policy {
            ProjectPresetPolicy::Cli { uptodate } => uptodate,
            ProjectPresetPolicy::Always => false,
        };
        preset::refresh(
            self.lookup(),
            raw,
            uptodate,
            if self.machine_process_only {
                preset::RefreshScope::MachineProcess(Some(selected))
            } else {
                preset::RefreshScope::Project(Some(selected))
            },
        )
        .map(|(raw, _)| raw)
    }

    pub(crate) fn load(
        self,
        input: &[u8],
        overrides: &ConfigOverrides,
        validate_post_process: bool,
        loaded: Option<Box<crate::project::LoadedProfileProject>>,
    ) -> Result<(Project, crate::options::flush_matrix::PreparationContext), SliceError> {
        if crate::InputFormat::detect(input) != crate::InputFormat::ThreeMf {
            return Err(SliceError::InvalidInput(
                "project-derived selection requires a 3MF project".to_owned(),
            ));
        }
        let connection_fields = loaded
            .as_deref()
            .map_or(RetainedConnectionFields::Reset, |project| {
                project.retained_connection_fields()
            });
        let (project, preparation) = match loaded {
            Some(project) => project.into_profile_project()?,
            None => crate::project::load_project_for_profiles(input)?,
        };
        let saved_bed = match self.source {
            RefreshSource::Native {
                slice_plate: Some(plate),
                enable_timelapse,
                ..
            } => project
                .capture_cli_refresh_bed()
                .map(|bed| (bed, (plate != 0).then_some(plate), enable_timelapse)),
            _ => None,
        };
        let cli_policy = (validate_post_process, connection_fields);
        let (project, preparation) =
            self.apply_to_project(project, preparation, overrides, cli_policy)?;
        let project = match saved_bed {
            Some((bed, plate, enable_timelapse)) => {
                bed.recenter(project, plate, enable_timelapse)?
            }
            None => project,
        };
        Ok((project, preparation))
    }

    pub(crate) fn apply_to_project(
        self,
        mut project: Project,
        preparation: crate::options::flush_matrix::PreparationContext,
        overrides: &ConfigOverrides,
        (validate_post_process, connection_fields): (bool, RetainedConnectionFields),
    ) -> Result<(Project, crate::options::flush_matrix::PreparationContext), SliceError> {
        if validate_post_process {
            crate::project_slice::validate_post_process(&project)?;
        }
        match self.policy {
            // Plater.cpp:11438-11442: a plater slice applies the bundle's selection from
            // `load_config_model` (:9622) and selects nothing.
            ProjectPresetPolicy::Always if let Some(opened) = self.opened => {
                opened.apply(&mut project, overrides)?;
            }
            ProjectPresetPolicy::Always => {
                let RefreshSource::Catalog { catalog, .. } = self.source else {
                    unreachable!("plater selection has a catalog")
                };
                // `load_project_preset` (`OrcaSlicer.cpp:3196-3199`) refreshes a project's own
                // machine and process values whenever the command line named no replacement for
                // them, which is a session's case, and `refresh_unlisted` (`:2778`) decides from
                // the whole saved column vector whether an unlisted key adopts the system value.
                // The selection then composes from the refreshed values, as the rest of the
                // command line's run reads the config `:3190` has written.
                let (mut refreshed, _) = preset::refresh(
                    self.lookup(),
                    &project.documents().project_settings_raw,
                    false,
                    preset::RefreshScope::Project(None),
                )?;
                apply_retained_preset_defaults(&mut refreshed, None)?;
                let (raw, selection, retained_thumbnails) = super::project_selection::refresh(
                    catalog,
                    &project,
                    &refreshed,
                    self.filename,
                    None,
                )?;
                project.apply_project_preset_selection(
                    raw,
                    selection,
                    overrides,
                    retained_thumbnails,
                )?;
            }
            ProjectPresetPolicy::Cli { uptodate } => {
                // Upstream runs this admission only for a machine config named by
                // --uptodate-settings, against that file (OrcaSlicer.cpp:2540,2545,2563-2600);
                // a bare --uptodate refresh applies the stored presets and checks no size.
                if uptodate && self.lookup().supplied_machine() {
                    self.reject_oversized_machine(&project)?;
                }
                let (mut raw, retained_thumbnails) = preset::refresh(
                    self.lookup(),
                    &project.documents().project_settings_raw,
                    uptodate,
                    preset::RefreshScope::Project(None),
                )?;
                // CLI:3167-3200 fills initially missing keys from the resolved system
                // preset before collection defaults can obscure their absence.
                if !self
                    .lookup()
                    .native_file_name(ProfileKind::Process, 0)
                    .is_some()
                {
                    connection_fields.apply_defaults(&mut raw)?;
                }
                project.apply_project_preset_refresh(raw, overrides, retained_thumbnails)?;
            }
        }
        Ok((project, preparation.for_overrides(overrides)))
    }

    fn reject_oversized_machine(&self, project: &Project) -> Result<(), SliceError> {
        let raw = &project.documents().project_settings_raw;
        let inherited = preset::strings(raw, "inherits_group");
        let names = preset::strings(raw, "printer_settings_id");
        let name = names.first().map(String::as_str).unwrap_or("");
        let slot = preset::strings(raw, "filament_settings_id").len() + 1;
        let name = preset::system_name(name, &inherited, slot);
        if name.is_empty() {
            return Ok(());
        }
        let Some(machine) = self.lookup().system(ProfileKind::Machine, name, slot)? else {
            return Ok(());
        };
        let old = preset::printable_size(raw);
        let new = preset::printable_size(&machine);
        if new.iter().all(|dimension| *dimension > 0)
            && old.iter().zip(new).any(|(old, new)| old > &new)
        {
            return Err(SliceError::PrintableSizeExceedsDefault {
                width: old[0],
                depth: old[1],
                height: old[2],
            });
        }
        Ok(())
    }

    pub(crate) fn place(self, project: &mut Project) {
        if self.placement == Placement::Center {
            super::super::project_slice::center_profile_project(project);
        }
    }
}
