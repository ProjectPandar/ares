use super::{
    ConfigSubstitution, MODEL_RELATIONSHIP_TYPE, PackagePath, Project, ProjectArchive,
    ProjectSettingsRaw, ROOT_RELATIONSHIPS_PATH, Relationships, SliceError, XmlRole,
    deserialize_xml, load_project_from_archive, load_project_raw, settings,
};
use crate::{profiles::RetainedConnectionFields, project::UpwardMachineSource};

pub(super) struct LoadedProjectData {
    pub project: Project,
    pub preparation: crate::options::flush_matrix::PreparationContext,
    pub sparse_settings: ProjectSettingsRaw,
    pub embedded_raw: Option<ProjectSettingsRaw>,
    pub upward_source: Result<Option<UpwardMachineSource>, String>,
}

type PrefetchedRoot = (Option<Vec<u8>>, Option<(PackagePath, Vec<u8>)>);

/// Reads `_rels/.rels` and the root model once before full package parsing to
/// reject unsupported newer application versions early while returning both
/// buffers for reuse.
pub(super) fn prefetch_and_check_version(
    archive: &mut ProjectArchive<'_>,
) -> Result<PrefetchedRoot, SliceError> {
    let root = PackagePath::root();
    let Ok(rels_bytes) = root
        .resolve(ROOT_RELATIONSHIPS_PATH)
        .and_then(|path| archive.read(&path))
    else {
        return Ok((None, None));
    };
    let Ok(rels) = deserialize_xml::<Relationships>(&rels_bytes, XmlRole::Relationships) else {
        return Ok((Some(rels_bytes), None));
    };
    let Ok(model_path) = rels.resolve_required(&root, MODEL_RELATIONSHIP_TYPE) else {
        return Ok((Some(rels_bytes), None));
    };
    let Ok(model_bytes) = archive.read(&model_path) else {
        return Ok((Some(rels_bytes), None));
    };
    if let Err(error @ SliceError::FileVersionNotSupported) =
        super::super::preset_version::check_root_model_bytes(&model_bytes)
    {
        return Err(error);
    }
    Ok((Some(rels_bytes), Some((model_path, model_bytes))))
}

pub(crate) struct LoadedProfileProject {
    project: Project,
    sparse_settings: ProjectSettingsRaw,
    embedded_raw: Option<ProjectSettingsRaw>,
    upward_source: Result<Option<UpwardMachineSource>, String>,
    pub(crate) replacement_upward: Option<Vec<String>>,
    preparation: crate::options::flush_matrix::PreparationContext,
    connection_fields: RetainedConnectionFields,
}

impl LoadedProfileProject {
    pub(crate) fn retained_connection_fields(&self) -> RetainedConnectionFields {
        self.connection_fields
    }

    pub(crate) fn is_bbl_family_3mf(&self) -> bool {
        self.project.documents().bbl_family_3mf
    }

    pub(crate) fn project(&self) -> &Project {
        &self.project
    }

    pub(crate) fn project_mut(&mut self) -> &mut Project {
        &mut self.project
    }

    pub(crate) fn substitutions(&self) -> &[ConfigSubstitution] {
        self.project.config_substitutions()
    }

    pub(crate) fn embedded_raw(&self) -> Option<&ProjectSettingsRaw> {
        self.embedded_raw.as_ref()
    }

    pub(crate) fn take_embedded_raw(&mut self) -> Option<ProjectSettingsRaw> {
        self.embedded_raw.take()
    }

    pub(crate) fn upward_source(&self) -> Result<Option<&UpwardMachineSource>, SliceError> {
        match &self.upward_source {
            Ok(source) => Ok(source.as_ref()),
            Err(message) => Err(SliceError::InvalidInput(message.clone())),
        }
    }

    pub(crate) fn take_upward_source(&mut self) -> Result<Option<UpwardMachineSource>, SliceError> {
        match &mut self.upward_source {
            Ok(source) => Ok(source.take()),
            Err(message) => Err(SliceError::InvalidInput(message.clone())),
        }
    }

    /// `OrcaSlicer.cpp:1895,3213,3344-3381`: an unmarked project under
    /// `--uptodate` writes the empty captured compatibility list.
    pub(crate) fn clear_print_compatible_printers(&mut self) -> Result<(), SliceError> {
        self.apply_unmarked_uptodate_fields(true, false)
    }

    /// `OrcaSlicer.cpp:1895,3213,3344-3381,3511-3545,3836-3846,4255`: unmarked
    /// `--uptodate` clears `print_compatible_printers` when no settings file is
    /// loaded and resets `filament_self_index` / variant layout when no
    /// filaments are loaded.
    pub(crate) fn apply_unmarked_uptodate_fields(
        &mut self,
        clear_compatible: bool,
        reset_filament_variants: bool,
    ) -> Result<(), SliceError> {
        if !clear_compatible && !reset_filament_variants {
            return Ok(());
        }
        let mut raw = match self.embedded_raw.clone() {
            Some(raw) => raw,
            None => self.project.documents().project_settings_raw.clone(),
        };
        for target in [&mut raw, &mut self.sparse_settings] {
            if clear_compatible {
                target.insert_strings("print_compatible_printers", &[]);
            }
            if reset_filament_variants {
                let count = target.decoded_vector_len("filament_extruder_variant");
                let indices = vec!["1".to_owned(); count];
                target.insert_strings("filament_self_index", &indices);
                target.normalize_filament_values_to_variants();
            }
        }
        let (resolved, settings) = settings::resolve(
            raw.clone(),
            &crate::ConfigOverrides::empty(),
            Some(self.connection_fields),
        )?;
        self.embedded_raw = Some(raw);
        self.project.set_embedded_settings(resolved, settings);
        Ok(())
    }

    pub(crate) fn validate_post_process(&self) -> Result<(), SliceError> {
        crate::project_slice::validate_post_process(&self.project)
    }

    pub(crate) fn check_mixed_filament_load(&self) -> Result<(), SliceError> {
        let Some(raw) = &self.embedded_raw else {
            return Ok(());
        };
        let (filament_count, _) = crate::project::embedded_mixed_metadata(raw);
        crate::project::check_mixed_load(&self.project, filament_count)
    }

    pub(crate) fn mixed_load_warning(&self) -> Option<String> {
        let (filament_count, entries) =
            crate::project::embedded_mixed_metadata(self.embedded_raw.as_ref()?);
        crate::project::inherits_group_warning(filament_count, entries)
    }

    pub(crate) fn open_named(
        input: &[u8],
        check_version: bool,
        filename: &str,
    ) -> Result<Self, SliceError> {
        let data = load_project_raw(
            input,
            &crate::ConfigOverrides::empty(),
            Some(RetainedConnectionFields::Reset),
            (true, check_version),
            filename,
        )?;
        Ok(Self::from_data(data, RetainedConnectionFields::Reset))
    }

    pub(crate) fn open_from_archive(
        archive: &mut ProjectArchive<'_>,
        filename: &str,
        check_version: bool,
        connection_fields: RetainedConnectionFields,
    ) -> Result<Self, SliceError> {
        let data = load_project_from_archive(
            archive,
            &crate::ConfigOverrides::empty(),
            Some(connection_fields),
            (true, check_version),
            filename,
        )?;
        Ok(Self::from_data(data, connection_fields))
    }

    pub(crate) fn open_for_export(
        archive: &mut ProjectArchive<'_>,
        filename: &str,
    ) -> Result<Self, SliceError> {
        let data = load_project_from_archive(
            archive,
            &crate::ConfigOverrides::default(),
            None,
            (true, false),
            filename,
        )?;
        Ok(Self::from_data(data, RetainedConnectionFields::Reset))
    }

    fn from_data(data: LoadedProjectData, connection_fields: RetainedConnectionFields) -> Self {
        Self {
            project: data.project,
            sparse_settings: data.sparse_settings,
            embedded_raw: data.embedded_raw,
            upward_source: data.upward_source,
            replacement_upward: None,
            preparation: data.preparation,
            connection_fields,
        }
    }

    pub(crate) fn into_direct_project(
        self,
        overrides: &crate::ConfigOverrides,
    ) -> Result<(Project, crate::options::flush_matrix::PreparationContext), SliceError> {
        let Self {
            mut project,
            sparse_settings,
            preparation,
            connection_fields,
            ..
        } = self;
        if !overrides.is_empty() {
            let (raw, settings) =
                settings::resolve(sparse_settings, overrides, Some(connection_fields))?;
            project.set_embedded_settings(raw, settings);
        }
        Ok((project, preparation))
    }

    pub(crate) fn into_profile_project(
        self,
    ) -> Result<(Project, crate::options::flush_matrix::PreparationContext), SliceError> {
        self.into_unretained_project(&crate::ConfigOverrides::empty())
    }

    pub(crate) fn into_unretained_project(
        self,
        overrides: &crate::ConfigOverrides,
    ) -> Result<(Project, crate::options::flush_matrix::PreparationContext), SliceError> {
        let Self {
            mut project,
            sparse_settings,
            preparation,
            ..
        } = self;
        let (raw, settings) = settings::resolve(sparse_settings, overrides, None)?;
        project.set_embedded_settings(raw, settings);
        Ok((project, preparation))
    }
}
