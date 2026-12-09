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
mod native;
pub use native::{NativeRefreshFile, NativeRefreshPresets};
mod retained_defaults;
pub(crate) use retained_defaults::{RetainedConnectionFields, apply_retained_preset_defaults};

use super::{Placement, ProfileKind, catalog::Catalog, project_selection::LoadedCatalog};
use crate::{
    ConfigOverrides, Project, ProjectSettings, SliceError,
    project::raw_settings::ProjectSettingsRaw,
};

/// PresetBundle::load_config_model (Plater.cpp:9622) selects presets at open.
pub(crate) fn select_imported_project_presets(
    project: &mut Project,
    filename: &str,
    catalog_json: &str,
    file_version: &str,
) -> Result<(), SliceError> {
    let catalog = super::project_selection::loaded_catalog(catalog_json)?;
    let (raw, selection) = super::project_selection::refresh(
        &catalog,
        project,
        &project.documents().project_settings_raw,
        filename,
        Some(file_version),
    )?;
    project.apply_project_preset_selection(
        raw,
        selection,
        &ConfigOverrides::default(),
        // CLI:3190 copies a preset's own value only where the project's saved columns ask
        // for it (:2775-2779); an open writes no such value, so it retains nothing of its own.
        false,
    )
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
}

pub(super) fn direct_refresh(
    catalog: &Catalog,
    raw: &ProjectSettingsRaw,
    skip_modified_gcodes: bool,
) -> Result<(ProjectSettingsRaw, bool), SliceError> {
    preset::refresh(
        PresetLookup::Catalog {
            catalog,
            skip_modified_gcodes,
        },
        raw,
        false,
        preset::RefreshScope::Project(None),
    )
}

pub(super) fn direct_refresh_filaments(
    catalog: &Catalog,
    raw: &ProjectSettingsRaw,
) -> Result<ProjectSettingsRaw, SliceError> {
    preset::refresh(
        PresetLookup::Catalog {
            catalog,
            skip_modified_gcodes: false,
        },
        raw,
        false,
        preset::RefreshScope::Filaments(None),
    )
    .map(|(raw, _)| raw)
}

pub(super) fn selection(input: &str) -> Result<Option<ProjectPresetPolicy>, SliceError> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Derived {
        from_project: bool,
        uptodate: Option<bool>,
        load_and_select: Option<LoadAndSelect>,
    }
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum LoadAndSelect {
        Always,
    }
    let fields: serde_json::Map<String, serde_json::Value> = serde_json::from_str(input)
        .map_err(|error| SliceError::InvalidInput(format!("invalid selection JSON: {error}")))?;
    if !fields.contains_key("from_project") {
        return Ok(None);
    }
    let derived: Derived =
        serde_json::from_value(serde_json::Value::Object(fields)).map_err(|error| {
            SliceError::InvalidInput(format!(
                "project-derived and explicit selections are exclusive: {error}"
            ))
        })?;
    if !derived.from_project {
        return Err(SliceError::InvalidInput(
            "from_project must be true".to_owned(),
        ));
    }
    let policy = match (derived.load_and_select, derived.uptodate) {
        (Some(LoadAndSelect::Always), None) => ProjectPresetPolicy::Always,
        (None, uptodate) => ProjectPresetPolicy::Cli {
            uptodate: uptodate.unwrap_or(false),
        },
        (Some(_), Some(_)) => {
            return Err(SliceError::InvalidInput(
                "uptodate and load_and_select are exclusive".to_owned(),
            ));
        }
    };
    Ok(Some(policy))
}

impl<'a> ProjectPresetRefresh<'a> {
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
        }
    }

    pub(crate) fn with_skip_modified_gcodes(mut self, enabled: bool) -> Self {
        if matches!(self.policy, ProjectPresetPolicy::Cli { .. }) {
            match &mut self.source {
                RefreshSource::Catalog {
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
            preset::RefreshScope::Project(Some(selected)),
        )
        .map(|(raw, _)| raw)
    }

    pub(crate) fn load(
        self,
        input: &[u8],
        overrides: &ConfigOverrides,
        validate_post_process: bool,
        loaded: Option<Box<crate::project::LoadedProfileProject>>,
    ) -> Result<
        (
            Project,
            crate::options::flush_matrix::PreparationContext,
            bool,
        ),
        SliceError,
    > {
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
        let (project, bed_grew) = match saved_bed {
            Some((bed, plate, enable_timelapse)) => {
                bed.recenter(project, plate, enable_timelapse)?
            }
            None => (project, false),
        };
        Ok((project, preparation, bed_grew))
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
                let (mut refreshed, preset_retained_thumbnails) = preset::refresh(
                    self.lookup(),
                    &project.documents().project_settings_raw,
                    false,
                    preset::RefreshScope::Project(None),
                )?;
                apply_retained_preset_defaults(&mut refreshed, None)?;
                let (raw, selection) = super::project_selection::refresh(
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
                    preset_retained_thumbnails,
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
                connection_fields.apply_defaults(&mut raw)?;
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
