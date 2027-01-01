//! Plater::priv::load_files multipart choices (Plater.cpp:10075–10125).

use super::{PlaterSession, session::SessionInput};
use crate::{ProfileRequest, Project, SliceError};

#[derive(Clone, Copy, Debug)]
pub struct StlFile<'a> {
    pub name: &'a str,
    pub bytes: &'a [u8],
}

#[derive(Clone, Copy, Debug)]
pub struct StlImportOptions {
    pub as_multipart: bool,
    pub auto_drop: bool,
}

impl PlaterSession {
    pub fn load_stl_files(
        files: &[StlFile<'_>],
        options: StlImportOptions,
    ) -> Result<Self, SliceError> {
        let mut project = Project::from_stl_files(files)?;
        project.place_stl_files(options);
        Ok(Self::with_stl_model(project))
    }

    pub async fn load_stl_files_with_profiles<'a>(
        files: &[StlFile<'_>],
        options: StlImportOptions,
        request: impl ProfileRequest<'a>,
    ) -> Result<Self, SliceError> {
        let model = Project::from_stl_files(files)?;
        let mut project = crate::profiles::with_edited_profile_source(
            crate::project_slice::ProjectInput::Model(&model, 1),
            (request.request(), request.composition()),
            &super::NO_EDITS,
            |source| crate::project_slice::load_profile_project(&source),
        )?;
        project.place_stl_files(options);
        Self::with_stl_model(project).with_new_project_tower()
    }

    pub fn load_model_files(
        files: &[StlFile<'_>],
        options: StlImportOptions,
    ) -> Result<Self, SliceError> {
        let mut project = Project::from_model_files(files)?;
        project.place_stl_files(options);
        Ok(Self::with_stl_model(project))
    }

    pub async fn load_model_files_with_profiles<'a>(
        files: &[StlFile<'_>],
        options: StlImportOptions,
        request: impl ProfileRequest<'a>,
    ) -> Result<Self, SliceError> {
        let model = Project::from_model_files(files)?;
        let mut project = crate::profiles::with_edited_profile_source(
            crate::project_slice::ProjectInput::Model(&model, 1),
            (request.request(), request.composition()),
            &super::NO_EDITS,
            |source| crate::project_slice::load_profile_project(&source),
        )?;
        project.place_stl_files(options);
        Self::with_stl_model(project).with_new_project_tower()
    }

    /// Opens an empty plater session with the selected presets, for one geometry load on an empty page.
    pub fn load_empty_with_profiles<'a>(
        request: impl ProfileRequest<'a>,
    ) -> Result<Self, SliceError> {
        let model = Project::from_stl_objects("combined", Vec::new());
        let project = crate::profiles::with_edited_profile_source(
            crate::project_slice::ProjectInput::Model(&model, 1),
            (request.request(), request.composition()),
            &super::NO_EDITS,
            |source| crate::project_slice::load_profile_project(&source),
        )?;
        Self::with_stl_model(project).with_new_project_tower()
    }

    pub(super) fn with_stl_model(project: Project) -> Self {
        let original = project.copy_stl_model();
        Self::from_source(SessionInput::Model(Box::new(original)), project)
    }
}
