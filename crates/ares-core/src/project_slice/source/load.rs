use crate::{ConfigOverrides, profiles::RetainedConnectionFields};

use super::ProjectInput;

impl<'a> ProjectInput<'a> {
    pub(crate) fn skip_fresh_stl(self) -> bool {
        match self {
            Self::ImportedStl(stl)
            | Self::OptionStl {
                input: crate::project_slice::option_stl::Input::Imported(stl),
                ..
            } => stl.cli_skip_fresh_stl,
            _ => false,
        }
    }

    pub(crate) fn skip_objects(self) -> &'a [i32] {
        match self {
            Self::ReplacementCliBytes { skip_objects, .. }
            | Self::SavedCliBytes { skip_objects, .. } => skip_objects,
            _ => &[],
        }
    }

    pub(crate) fn repetitions(self) -> i32 {
        match self {
            Self::ReplacementCliBytes { repetitions, .. }
            | Self::SavedCliBytes { repetitions, .. } => repetitions,
            Self::Model(_, repetitions) => repetitions,
            _ => 1,
        }
    }

    /// Copies need one selected plate (`OrcaSlicer.cpp:4938-4949`).
    pub(crate) fn admit_repetitions(self, plate: Option<u32>) -> Result<(), crate::SliceError> {
        if self.repetitions() > 1 && plate.is_none() {
            return Err(crate::SliceError::RepetitionsOfAllPlates);
        }
        Ok(())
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
            Self::Model(..)
            | Self::LoadedModel(..)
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
        (validate_post_process, skip_modified_gcodes, loaded, filename): (
            bool,
            bool,
            Option<Box<crate::project::LoadedProfileProject>>,
            &str,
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
                let (mut project, mut preparation) = match refresh {
                    Some(refresh) => {
                        refresh.load(bytes, overrides, (validate_post_process, loaded, filename))?
                    }
                    None if saved_cli || system_catalog.is_some() => match loaded {
                        Some(project) => project.into_profile_project()?,
                        None => crate::project::load_project_for_profiles(bytes, filename)?,
                    },
                    None => match loaded {
                        Some(project) => project.into_direct_project(overrides)?,
                        None => crate::project::load_project_with_preparation(
                            bytes, overrides, filename,
                        )?,
                    },
                };
                // CLI::run collects the retained names only for BBL-family 3MFs.
                let embedded_only = saved_cli && !project.documents().bbl_family_3mf;
                if embedded_only && refresh.is_none() && !overrides.is_empty() {
                    preparation
                        .bind_loaded_nozzle_count(&project.documents().project_settings_raw)?;
                    project.apply_project_config(
                        project.documents().project_settings_raw.clone(),
                        overrides,
                        false,
                    )?;
                } else if !embedded_only
                    && refresh.is_none()
                    && (saved_cli || system_catalog.is_some())
                {
                    super::input::apply_direct_catalog(
                        &mut project,
                        (system_catalog, skip_modified_gcodes),
                        overrides,
                        connection_fields,
                        &mut preparation,
                    )?;
                }
                Ok((project, preparation.for_overrides(overrides)))
            }
            Self::Assembly(assembly) => match &assembly.source {
                crate::project::assembly::AssemblySource::Archive(file) => {
                    let (mut project, preparation) = crate::project::load_project_with_preparation(
                        file.bytes, overrides, file.path,
                    )?;
                    project.assemble_loaded_archive()?;
                    Ok((project, preparation.for_overrides(overrides)))
                }
                crate::project::assembly::AssemblySource::Model(model)
                | crate::project::assembly::AssemblySource::List(model, _) => {
                    let (mut project, preparation) = Self::Model(model, 1).load(
                        overrides,
                        refresh,
                        system_catalog,
                        (
                            validate_post_process,
                            skip_modified_gcodes,
                            loaded,
                            filename,
                        ),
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
                crate::project_slice::option_stl::load_input(input, options, overrides)
            }
            Self::ImportedStl(_) => unreachable!("imported STL requires profiles or options"),
            Self::ImportedObj(_) => unreachable!("imported OBJ requires profiles"),
            Self::LoadedModel(..) => unreachable!("loaded model requires profiles"),
            Self::ImportedThreeMf(model, decision, opened) => {
                if let Some(refresh) = refresh
                    && decision == crate::ThreeMfImportDecision::Project
                {
                    let preparation = crate::options::flush_matrix::PreparationContext::capture(
                        &model.documents().project_settings_raw,
                        overrides,
                        model.documents().bbl_family_3mf,
                    )?;
                    refresh.with_opened(opened).apply_to_project(
                        model.copy_for_slice(),
                        preparation,
                        overrides,
                        (
                            validate_post_process,
                            RetainedConnectionFields::Reset,
                            filename,
                        ),
                    )
                } else {
                    // Geometry imports already carry the selected presets (Plater.cpp:9451–9622).
                    model.prepare_import_slice(overrides)
                }
            }
            Self::Model(model, _) => {
                if refresh.is_some() {
                    return Err(crate::SliceError::InvalidInput(
                        "project preset refresh requires a 3MF input".to_owned(),
                    ));
                }
                let mut preparation = crate::options::flush_matrix::PreparationContext::capture(
                    &model.documents().project_settings_raw,
                    overrides,
                    model.documents().bbl_family_3mf,
                )?;
                preparation.bind_loaded_nozzle_count(&model.documents().project_settings_raw)?;
                if model.cli_filament_count() > 0 {
                    preparation.bind_filament_count(model.cli_filament_count());
                }
                let mut project = model.copy_for_slice();
                refresh_model_overrides(&mut project, model, overrides)?;
                Ok((project, preparation))
            }
        }?;
        Ok((project, preparation))
    }
}

fn refresh_model_overrides(
    project: &mut crate::Project,
    model: &crate::Project,
    overrides: &ConfigOverrides,
) -> Result<(), crate::SliceError> {
    if overrides.is_empty() {
        return Ok(());
    }
    let raw = &model.documents().project_settings_raw;
    let keep_tower = !overrides.contains_key("wipe_tower_x")
        && !overrides.contains_key("wipe_tower_y")
        && raw.contains_key("wipe_tower_x")
        && raw.contains_key("wipe_tower_y");
    let tower = keep_tower.then(|| {
        let print = &model.settings().project.print;
        (
            print.wipe_tower_x.0.iter().map(|v| v.0).collect(),
            print.wipe_tower_y.0.iter().map(|v| v.0).collect(),
        )
    });
    project.apply_project_preset_refresh(raw.clone(), overrides, false)?;
    if let Some(positions) = tower {
        project.apply_plater_edits(&crate::plater::PlaterEdits {
            wipe_tower: Some(positions),
            ..crate::plater::PlaterEdits::NONE
        });
    }
    Ok(())
}
