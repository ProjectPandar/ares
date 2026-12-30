//! STEP reader decision and engine-side project/model wrappers.

use ares_cad::{CadImportOptions, NamedMesh};

use crate::{InputFormat, Model, Project, SliceError};

/// Alias for [`CadImportOptions`] for STEP-specific callers (`STEP.hpp:57-61`).
pub type StepImportOptions = CadImportOptions;

pub(crate) fn looks_like_step(input: &[u8]) -> bool {
    ares_cad::step::looks_like_step(input)
}

impl From<ares_cad::Error> for SliceError {
    fn from(error: ares_cad::Error) -> Self {
        match error {
            ares_cad::Error::Empty => Self::EmptyInput,
            ares_cad::Error::Invalid(message) => Self::InvalidInput(message),
        }
    }
}

/// The one place that decides who reads STEP bytes.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn read_step(
    input: &[u8],
    options: CadImportOptions,
) -> Result<Vec<NamedMesh>, SliceError> {
    Ok(ares_cad::step::load_step_meshes(input, options)?)
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn read_step(
    _input: &[u8],
    _options: CadImportOptions,
) -> Result<Vec<NamedMesh>, SliceError> {
    Err(SliceError::InvalidInput(
        "STEP input is read by the STEP module".to_owned(),
    ))
}

pub fn load_step_project(
    input: &[u8],
    filename: &str,
    options: CadImportOptions,
) -> Result<Project, SliceError> {
    let meshes = read_step(input, options)?;
    crate::cad::named_meshes_to_project(filename, meshes)
}

pub fn load_step_model(input: &[u8], options: CadImportOptions) -> Result<Model, SliceError> {
    let meshes = read_step(input, options)?;
    Ok(crate::cad::named_meshes_to_model(InputFormat::Step, meshes))
}

pub fn step_triangle_count(input: &[u8], options: CadImportOptions) -> Result<usize, SliceError> {
    let meshes = read_step(input, options)?;
    Ok(meshes.iter().map(|mesh| mesh.triangles.len()).sum())
}
