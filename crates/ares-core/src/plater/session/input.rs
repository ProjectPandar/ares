//! Original slicing input, separate from the edited model.

use super::PlaterSession;
use crate::profiles::entry::ProfileSettings;
use crate::{ProfileRequest, Project, SliceError};

pub(in crate::plater) enum SessionInput {
    Bytes(Vec<u8>),
    Model(Box<Project>),
}

impl PlaterSession {
    pub fn input(&self) -> Option<&[u8]> {
        match &self.input {
            SessionInput::Bytes(bytes) => Some(bytes),
            SessionInput::Model(_) => None,
        }
    }

    pub(in crate::plater) fn source(&self) -> crate::project_slice::ProjectInput<'_> {
        if let Some((model, decision)) = self.imported_model() {
            crate::project_slice::ProjectInput::ImportedThreeMf(
                model,
                decision,
                self.opened_selection.as_ref(),
            )
        } else {
            match &self.input {
                SessionInput::Bytes(bytes) => crate::project_slice::ProjectInput::Bytes(bytes),
                SessionInput::Model(model) => crate::project_slice::ProjectInput::Model(model),
            }
        }
    }

    pub async fn profile_settings<'a>(
        &self,
        request: impl ProfileRequest<'a>,
    ) -> Result<ProfileSettings, SliceError> {
        crate::profiles::with_edited_profile_source(
            self.source(),
            (request.request(), request.composition()),
            &super::super::NO_EDITS,
            |source| {
                let project = crate::project_slice::load_profile_project(&source)?;
                Ok(ProfileSettings(
                    project.documents().project_settings_raw.clone(),
                ))
            },
        )
    }

    pub(in crate::plater) fn with_project(input: Vec<u8>, project: Project) -> Self {
        Self::from_source(SessionInput::Bytes(input), project)
    }

    /// Marks this session's plate list as the CLI `PartPlateList` (`m_plater == nullptr`).
    pub(in crate::plater) fn mark_command_line(&mut self) {
        self.plates.mark_command_line();
    }
}

impl PlaterSession {
    pub(in crate::plater) fn with_project(input: Vec<u8>, project: Project) -> Self {
        let mut session = Self::from_source(SessionInput::Bytes(input), project);
        session.clear_calibration();
        session
    }

    /// `Plater.cpp:9004` (`load_files`): loading a model ends calibration mode.
    pub(in crate::plater) fn clear_calibration(&mut self) {
        self.calibration = None;
    }
}
