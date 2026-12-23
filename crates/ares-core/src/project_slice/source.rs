use crate::{
    ConfigOverrides, profiles::RetainedConnectionFields, project::raw_settings::ProjectSettingsRaw,
};

/// Input bytes and caller-selected plate/config. Loading occurs only at the
/// existing project-state seam; no intermediate archive is serialized.
pub(crate) struct ProjectSource<'a> {
    pub(crate) input: ProjectInput<'a>,
    pub(crate) loaded: Option<Box<crate::project::LoadedProfileProject>>,
    pub(crate) plate: Option<u32>,
    pub(crate) profile: Option<ProfileInput<'a>>,
    pub(crate) refresh: Option<crate::profiles::ProjectPresetRefresh<'a>>,
    pub(crate) system_catalog: Option<&'a crate::PresetCatalogHandle>,
    /// User option overrides (M854); empty for the unedited document.
    pub(crate) overrides: &'a ConfigOverrides,
    /// Adapter boundary: apply once, validate, then process (`Print.hpp:911,935`).
    pub(crate) validate_print: bool,
    /// Check the imported 3MF's `post_process` before preset overlay.
    pub(crate) validate_post_process: bool,
    pub(crate) allow_mix_temp: bool,
    /// Whether this is a CLI main preparation that reapplies `m_extra_config` at plate apply
    /// (`OrcaSlicer.cpp:6924-6926`); plater preparations do not.
    pub(crate) cli: bool,
    /// CLI-only mixed-filament admission (`OrcaSlicer.cpp:4229-4240,6680-6721`).
    pub(crate) cli_mixed_filament_checks: bool,
    /// `DynamicPrintConfig::validate` of the loaded config, which the CLI rejects on
    /// (`OrcaSlicer.cpp:4277-4282`); the GUI only warns at load (`Plater.cpp:9466-9481`).
    pub(crate) validate_config: bool,
    /// Include the CLI's positive flow and clearance checks in loaded-config validation.
    pub(crate) validate_loaded_config: bool,
    pub(crate) skip_modified_gcodes: bool,
    pub(crate) orient: bool,
    pub(crate) upward: Option<CliUpwardMachine<'a>>,
    /// The CLI's success report values, filled once the plate is set up.
    pub(crate) sliced_plate: Option<&'a mut SlicedPlate>,
    pub(crate) max_triangle_count: i32,
    pub(crate) custom_gcodes: Option<(i32, crate::CustomGCodeInfo)>,
    pub(crate) downward: Option<crate::downward::ProjectCheck<'a>>,
    pub(crate) hub_ams: Option<crate::profiles::HubAmsSync<'a>>,
    /// Plater edits applied to the loaded model (empty for a plain slice).
    pub(crate) edits: &'a crate::plater::PlaterEdits,
}

impl ProjectSource<'_> {
    pub(super) fn uses_fresh_plate_map_mode(&self) -> bool {
        // OrcaSlicer.cpp:6924–6926 reapplies explicit settings after the plate config.
        let key = "filament_map_mode";
        !self.input.has_embedded_3mf()
            && !self.overrides.contains_key(key)
            && !matches!(self.input, ProjectInput::OptionStl { options, .. } if options.values().contains_key(key))
    }
}

/// CLI byte resources and the report snapshot written at CLI:2656. The
/// source is obtained from core before the adapter reads its resource file.
pub struct CliUpwardMachine<'a> {
    pub source: Option<crate::UpwardMachineSource>,
    pub input: crate::UpwardMachineInput<'a>,
    pub report: &'a mut Vec<String>,
}

impl CliUpwardMachine<'_> {
    pub(super) fn commit(self) -> Result<(), crate::SliceError> {
        *self.report = match self.source {
            Some(original) => original.select(self.input)?,
            None => Vec::new(),
        };
        Ok(())
    }
}

/// The plate values of the CLI's success report (`OrcaSlicer.cpp:8126-8136` at v2.5.0-beta
/// `345efec64`): `sliced_plate_info.triangle_count` (`:6576-6640`) and `sliced_info`'s
/// `layer_height`, `wall_loops`, `sparse_infill_density` (`:6926-6931`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SlicedPlate {
    /// `PrintObject` warnings captured before export, including on later failure.
    pub warnings: Vec<crate::PrintWarning>,
    /// Original upward vector committed after compatibility (OrcaSlicer.cpp:3005).
    pub upward_machines: Vec<String>,
    pub triangle_count: usize,
    /// `sliced_plate_info_t.sliced_count` when repetitions were duplicated (`OrcaSlicer.cpp:8130`).
    pub sliced_count: Option<u32>,
    /// The f32-stored value widened to f64.
    pub layer_height: f64,
    pub wall_loops: i32,
    pub sparse_infill_density: f64,
    /// Requested object bounding-box dimensions for the selected plate in millimetres.
    pub object_size: Option<[f64; 3]>,
    pub(super) slicedata: Vec<super::slicedata::SliceDataObject>,
}

impl SlicedPlate {
    pub fn with_size(measure: bool) -> Self {
        Self {
            object_size: measure.then_some([0.0; 3]),
            ..Self::default()
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct ProfileInput<'a> {
    pub(crate) filename: &'a str,
    pub(crate) composed: &'a crate::profiles::ComposedProfile,
    pub(crate) raw: &'a ProjectSettingsRaw,
    /// Merged raw per selected filament (`OrcaSlicer.cpp:3301` slot overlay).
    pub(crate) filament_raws: &'a [ProjectSettingsRaw],
    /// Loaded `--load-settings` machine/process descriptors for the
    /// `OrcaSlicer.cpp:2575-2620` loaded-names adjudication; `None` on
    /// the catalog/profile paths.
    pub(crate) load_names: Option<&'a super::compatibility::LoadedPresetNames>,
    pub(crate) retained_refresh: Option<crate::profiles::ProjectPresetRefresh<'a>>,
    /// The plater's `PresetBundle::full_fff_config` groups; `None` composes as the CLI.
    pub(crate) full_fff_config: Option<&'a crate::profiles::FullFffGroups>,
    pub(crate) placement: crate::profiles::Placement,
    pub(crate) enable_timelapse: bool,
}

impl<'a> ProfileInput<'a> {
    pub(super) fn printer_name(self) -> &'a str {
        &self
            .composed
            .settings()
            .project
            .preset
            .printer_settings_id
            .0
    }
}

mod input;
pub(crate) use input::ProjectInput;

impl<'a> ProjectInput<'a> {
    pub(super) fn skip_fresh_stl(self) -> bool {
        match self {
            Self::ImportedStl(stl)
            | Self::OptionStl {
                input: super::option_stl::Input::Imported(stl),
                ..
            } => stl.cli_skip_fresh_stl,
            _ => false,
        }
    }

    pub(super) fn skip_objects(self) -> &'a [i32] {
        match self {
            Self::ReplacementCliBytes { skip_objects, .. }
            | Self::SavedCliBytes { skip_objects, .. } => skip_objects,
            _ => &[],
        }
    }

    pub(super) fn repetitions(self) -> i32 {
        match self {
            Self::ReplacementCliBytes { repetitions, .. }
            | Self::SavedCliBytes { repetitions, .. } => repetitions,
            _ => 1,
        }
    }

    pub(crate) fn has_embedded_3mf(self) -> bool {
        match self {
            Self::Bytes(bytes)
            | Self::ReplacementCliBytes { bytes, .. }
            | Self::SavedCliBytes { bytes, .. } => {
                crate::InputFormat::detect(bytes) == crate::InputFormat::ThreeMf
            }
            Self::Assembly(assembly) => assembly.archive().is_some(),
            Self::ImportedThreeMf(..) | Self::SavedModel(..) => true,
            Self::Model(_)
            | Self::ImportedStl(_)
            | Self::ImportedObj(_)
            | Self::OptionStl { .. } => false,
        }
    }

    pub(crate) fn load(
        self,
        overrides: &ConfigOverrides,
        refresh: Option<crate::profiles::ProjectPresetRefresh<'_>>,
        system_catalog: Option<&crate::PresetCatalogHandle>,
        (validate_post_process, skip_modified_gcodes, loaded): (
            bool,
            bool,
            Option<Box<crate::project::LoadedProfileProject>>,
        ),
    ) -> Result<
        (
            crate::Project,
            crate::options::flush_matrix::PreparationContext,
        ),
        crate::SliceError,
    > {
        let (project, preparation) = match self {
            Self::SavedModel(..) => unreachable!("saved positional models load with profiles"),
            Self::Bytes(bytes)
            | Self::ReplacementCliBytes { bytes, .. }
            | Self::SavedCliBytes { bytes, .. } => {
                let saved_cli = matches!(self, Self::SavedCliBytes { .. });
                let connection_fields = loaded.as_deref().map_or(
                    RetainedConnectionFields::Reset,
                    crate::project::LoadedProfileProject::retained_connection_fields,
                );
                let (mut project, preparation) = match refresh {
                    Some(refresh) => {
                        refresh.load(bytes, overrides, validate_post_process, loaded)?
                    }
                    None if saved_cli || system_catalog.is_some() => match loaded {
                        Some(project) => project.into_profile_project()?,
                        None => crate::project::load_project_for_profiles(bytes)?,
                    },
                    None => match loaded {
                        Some(project) => project.into_direct_project(overrides)?,
                        None => crate::project::load_project_with_preparation(bytes, overrides)?,
                    },
                };
                // CLI::run collects the retained names only for BBL-family 3MFs.
                let embedded_only = saved_cli && !project.documents().bbl_family_3mf;
                if embedded_only && !overrides.is_empty() {
                    project.apply_project_config(
                        project.documents().project_settings_raw.clone(),
                        overrides,
                        false,
                    )?;
                } else if !embedded_only
                    && refresh.is_none()
                    && (saved_cli || system_catalog.is_some())
                {
                    apply_direct_catalog(
                        &mut project,
                        system_catalog,
                        overrides,
                        skip_modified_gcodes,
                        connection_fields,
                    )?;
                }
                Ok((project, preparation.for_overrides(overrides)))
            }
            Self::Assembly(assembly) => match &assembly.source {
                crate::project::assembly::AssemblySource::Archive(file) => {
                    let (mut project, preparation) =
                        crate::project::load_project_with_preparation(file.bytes, overrides)?;
                    project.assemble_loaded_archive()?;
                    Ok((project, preparation.for_overrides(overrides)))
                }
                crate::project::assembly::AssemblySource::Model(model)
                | crate::project::assembly::AssemblySource::List(model, _) => {
                    let (mut project, preparation) = Self::Model(model).load(
                        overrides,
                        refresh,
                        system_catalog,
                        (validate_post_process, skip_modified_gcodes, loaded),
                    )?;
                    if let crate::project::assembly::AssemblySource::List(_, arrangement) =
                        &assembly.source
                    {
                        project = crate::plater::place_cli_assembly_list(
                            project,
                            arrangement,
                            assembly.arrange_options,
                            (&preparation, overrides),
                        )?;
                    } else {
                        project.place_fixed_assembly_plates(&[]);
                    }
                    Ok((project, preparation))
                }
            },
            Self::OptionStl { input, options } => {
                super::option_stl::load_input(input, options, overrides)
            }
            Self::ImportedStl(_) => unreachable!("imported STL requires profiles or options"),
            Self::ImportedObj(_) => unreachable!("imported OBJ requires profiles"),
            Self::ImportedThreeMf(model, decision, opened) => {
                if let Some(refresh) = refresh
                    && decision == crate::ThreeMfImportDecision::Project
                {
                    let preparation = crate::options::flush_matrix::PreparationContext::capture(
                        &model.documents().project_settings_raw,
                        overrides,
                    )?;
                    refresh.with_opened(opened).apply_to_project(
                        model.copy_for_slice(),
                        preparation,
                        overrides,
                        (validate_post_process, RetainedConnectionFields::Reset),
                    )
                } else {
                    // Geometry imports already carry the selected presets (Plater.cpp:9451–9622).
                    model.prepare_import_slice(overrides)
                }
            }
            Self::Model(model) => {
                if refresh.is_some() {
                    return Err(crate::SliceError::InvalidInput(
                        "project preset refresh requires a 3MF input".to_owned(),
                    ));
                }
                let preparation = crate::options::flush_matrix::PreparationContext::capture(
                    &model.documents().project_settings_raw,
                    overrides,
                )?;
                let mut project = model.copy_for_slice();
                if !overrides.is_empty() {
                    project.apply_project_preset_refresh(
                        model.documents().project_settings_raw.clone(),
                        overrides,
                        false,
                    )?;
                }
                Ok((project, preparation))
            }
        }?;
        Ok((project, preparation))
    }
}

fn apply_direct_catalog(
    project: &mut crate::Project,
    catalog: Option<&crate::PresetCatalogHandle>,
    overrides: &ConfigOverrides,
    skip_modified_gcodes: bool,
    connection_fields: RetainedConnectionFields,
) -> Result<(), crate::SliceError> {
    let embedded = &project.documents().project_settings_raw;
    let (mut raw, retained_thumbnails) = match catalog {
        Some(catalog) => catalog.refresh_direct(embedded, skip_modified_gcodes)?,
        None => (embedded.clone(), false),
    };
    connection_fields.apply_defaults(&mut raw)?;
    project.apply_project_preset_refresh(raw, overrides, retained_thumbnails)
}

pub(super) enum PlateInput<'a> {
    Source {
        project: Box<ProjectSource<'a>>,
        cli_manual_filament_check: bool,
    },
    Applied(Box<super::state::AppliedPlate>),
}

pub(super) trait ProjectBytes<'a> {
    fn into_plate_input(self) -> PlateInput<'a>;
}

impl<'a> ProjectBytes<'a> for PlateInput<'a> {
    fn into_plate_input(self) -> PlateInput<'a> {
        self
    }
}

impl<'a> ProjectBytes<'a> for ProjectSource<'a> {
    fn into_plate_input(self) -> PlateInput<'a> {
        PlateInput::Source {
            project: Box::new(self),
            cli_manual_filament_check: false,
        }
    }
}

impl<'a, T: AsRef<[u8]> + ?Sized> ProjectBytes<'a> for &'a T {
    fn into_plate_input(self) -> PlateInput<'a> {
        ProjectSource::from(self.as_ref()).into_plate_input()
    }
}

static EMPTY_OVERRIDES: ConfigOverrides = ConfigOverrides::empty();

impl<'a> From<&'a [u8]> for ProjectSource<'a> {
    fn from(bytes: &'a [u8]) -> Self {
        Self {
            loaded: None,
            input: ProjectInput::Bytes(bytes),
            plate: None,
            profile: None,
            refresh: None,
            system_catalog: None,
            overrides: &EMPTY_OVERRIDES,
            validate_print: false,
            validate_post_process: false,
            allow_mix_temp: false,
            cli: false,
            cli_mixed_filament_checks: false,
            validate_config: true,
            validate_loaded_config: false,
            skip_modified_gcodes: false,
            orient: false,
            upward: None,
            sliced_plate: None,
            max_triangle_count: 0,
            custom_gcodes: None,
            downward: None,
            hub_ams: None,
            edits: &crate::plater::NO_EDITS,
        }
    }
}
