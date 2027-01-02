//! STEP plater session loaders (`Model::read_from_step`, `Plater.cpp:9784-9825`).

use super::{PlaterSession, session::SessionInput};
use crate::{CadImportOptions, InputFormat, NamedMesh, ProfileRequest, Project, SliceError};

impl PlaterSession {
    pub(super) fn load_detected(input: Vec<u8>) -> Result<Self, SliceError> {
        match InputFormat::detect(&input) {
            InputFormat::Step => Self::load_step(&input, "input.step", CadImportOptions::default()),
            format => {
                let three_mf = format == InputFormat::ThreeMf;
                let auxiliary = if three_mf {
                    crate::project::export::archive_auxiliaries(&input)?
                } else {
                    Vec::new()
                };
                let mut project = crate::load_project(&input)?;
                project.make_instance_labels_unique();
                project.ensure_window_on_bed(true);
                let mut session = Self::with_project(input, project).with_auxiliary(auxiliary);
                if three_mf {
                    let volume_types = session
                        .project
                        .settings()
                        .project
                        .gcode
                        .nozzle_volume_type
                        .0
                        .clone();
                    session.seed_nozzle_stats(None, &volume_types);
                }
                Ok(session)
            }
        }
    }

    /// Named fresh model loader for the browser plater (`Plater::load_files`):
    /// the new formats use the named model boundary and place on the bed.
    pub fn load_model_file(input: &[u8], filename: &str) -> Result<Self, SliceError> {
        let loaded = crate::read_model_file(filename, input)?;
        let orientation = loaded
            .project
            .settings()
            .printer
            .remaining
            .preferred_orientation
            .0;
        let bed = crate::project_slice::bed_center(
            &loaded.project.settings().printer.remaining.printable_area,
        );
        let project = crate::finish_model_file(
            loaded,
            crate::ModelFileDecisions::default(),
            orientation,
            bed,
        )?;
        Ok(Self::with_stl_model(project))
    }

    /// Browser model-file profile path: use the already parsed model and the
    /// question answers without reading the bytes again.
    pub fn load_loaded_model_with_profiles<'a>(
        loaded: &crate::LoadedModelFile,
        request: impl ProfileRequest<'a>,
    ) -> Result<Self, SliceError> {
        let project = crate::profiles::profile_placed_loaded_project(loaded, request)?;
        Ok(Self::with_stl_model(project))
    }

    /// Browser model-file profile path from bytes (a later preset change).
    pub fn load_model_file_with_profiles<'a>(
        input: &[u8],
        filename: &str,
        request: impl ProfileRequest<'a>,
    ) -> Result<Self, SliceError> {
        let loaded = crate::read_model_file(filename, input)?;
        Self::load_loaded_model_with_profiles(&loaded, request)
    }

    pub fn load_step(
        input: &[u8],
        filename: &str,
        options: CadImportOptions,
    ) -> Result<Self, SliceError> {
        let project = crate::step::load_step_project(input, filename, options)?;
        Ok(Self::with_cad_model(project))
    }

    pub async fn load_step_with_profiles<'a>(
        input: &[u8],
        filename: &str,
        options: CadImportOptions,
        request: impl ProfileRequest<'a>,
    ) -> Result<Self, SliceError> {
        let model = crate::step::load_step_project(input, filename, options)?;
        Self::load_cad_model_with_profiles(model, request)
    }

    /// STEP session from the browser STEP module's solid meshes.
    pub fn load_step_meshes(meshes: Vec<NamedMesh>, filename: &str) -> Result<Self, SliceError> {
        let project = crate::step::load_step_project_from_meshes(meshes, filename)?;
        Ok(Self::with_cad_model(project))
    }

    pub async fn load_step_meshes_with_profiles<'a>(
        meshes: Vec<NamedMesh>,
        filename: &str,
        request: impl ProfileRequest<'a>,
    ) -> Result<Self, SliceError> {
        let model = crate::step::load_step_project_from_meshes(meshes, filename)?;
        Self::load_cad_model_with_profiles(model, request)
    }

    fn load_cad_model_with_profiles<'a>(
        model: Project,
        request: impl ProfileRequest<'a>,
    ) -> Result<Self, SliceError> {
        let project = crate::profiles::with_edited_profile_source(
            crate::project_slice::ProjectInput::Model(&model, 1),
            (request.request(), request.composition()),
            &super::NO_EDITS,
            |source| crate::project_slice::load_and_place(&source, source.profile.unwrap()),
        )?;
        Ok(Self::with_cad_model(project))
    }

    fn with_cad_model(mut project: Project) -> Self {
        project.center_window_volumes();
        project.ensure_window_on_bed(false);
        let original = project.copy_stl_model();
        Self::from_source(SessionInput::Model(Box::new(original)), project)
    }
}
