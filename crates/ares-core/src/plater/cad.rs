//! STEP plater session loaders (`Model::read_from_step`, `Plater.cpp:9784-9825`).

use super::{PlaterSession, session::SessionInput};
use crate::{CadImportOptions, InputFormat, ProfileRequest, Project, SliceError};

impl PlaterSession {
    pub(super) fn load_detected(input: Vec<u8>) -> Result<Self, SliceError> {
        match InputFormat::detect(&input) {
            InputFormat::Step => Self::load_step(&input, "input.step", CadImportOptions::default()),
            _ => {
                let project = crate::load_project(&input)?;
                Ok(Self::with_project(input, project))
            }
        }
    }

    pub fn load_step(
        input: &[u8],
        filename: &str,
        options: CadImportOptions,
    ) -> Result<Self, SliceError> {
        let meshes = crate::step::read_step(input, options)?;
        let project = crate::cad::named_meshes_to_project(filename, meshes)?;
        Ok(Self::with_cad_model(project))
    }

    pub async fn load_step_with_profiles<'a>(
        input: &[u8],
        filename: &str,
        options: CadImportOptions,
        request: impl ProfileRequest<'a>,
    ) -> Result<Self, SliceError> {
        let meshes = crate::step::read_step(input, options)?;
        let model = crate::cad::named_meshes_to_project(filename, meshes)?;
        Self::load_cad_model_with_profiles(model, request)
    }

    fn load_cad_model_with_profiles<'a>(
        model: Project,
        request: impl ProfileRequest<'a>,
    ) -> Result<Self, SliceError> {
        let project = crate::profiles::with_edited_profile_source(
            crate::project_slice::ProjectInput::Model(&model),
            (request.request(), request.composition()),
            &super::NO_EDITS,
            |source| crate::project_slice::load_and_place(&source, source.profile.unwrap()),
        )?;
        Ok(Self::with_cad_model(project))
    }

    fn with_cad_model(project: Project) -> Self {
        let original = project.copy_stl_model();
        Self::from_source(SessionInput::Model(Box::new(original)), project)
    }
}
