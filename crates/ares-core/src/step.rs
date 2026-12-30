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
    load_step_project_from_meshes(meshes, filename)
}

pub fn load_step_project_from_meshes(
    meshes: Vec<NamedMesh>,
    filename: &str,
) -> Result<Project, SliceError> {
    crate::cad::named_meshes_to_project(filename, meshes)
}

pub fn load_step_model(input: &[u8], options: CadImportOptions) -> Result<Model, SliceError> {
    let meshes = read_step(input, options)?;
    load_step_model_from_meshes(meshes)
}

pub fn load_step_model_from_meshes(meshes: Vec<NamedMesh>) -> Result<Model, SliceError> {
    Ok(crate::cad::named_meshes_to_model(InputFormat::Step, meshes))
}

/// Rebuilds solid meshes from the browser STEP module's `names` JSON,
/// nine-number triangle points and per-solid triangle counts (ARD-0143).
pub fn step_meshes_from_parts(
    names_json: &str,
    points: &[f64],
    triangle_counts: &[u32],
) -> Result<Vec<NamedMesh>, SliceError> {
    let names: Vec<String> = serde_json::from_str(names_json)
        .map_err(|error| SliceError::InvalidInput(format!("invalid STEP solid names: {error}")))?;
    if names.len() != triangle_counts.len() {
        return Err(SliceError::InvalidInput(format!(
            "STEP solid names count {} does not match triangle count list {}",
            names.len(),
            triangle_counts.len()
        )));
    }
    let triangles = triangle_counts
        .iter()
        .try_fold(0usize, |total, &count| total.checked_add(count as usize));
    let expected_points = triangles.and_then(|total| total.checked_mul(9));
    if expected_points != Some(points.len()) {
        return Err(SliceError::InvalidInput(format!(
            "STEP points length {} does not match triangle counts",
            points.len()
        )));
    }
    let (chunks, _) = points.as_chunks::<9>();
    let mut chunks = chunks.iter();
    let mut meshes = Vec::with_capacity(names.len());
    for (name, &count) in names.into_iter().zip(triangle_counts) {
        let mut solid = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let chunk = chunks.next().expect("points length was checked");
            solid.push([
                [chunk[0], chunk[1], chunk[2]],
                [chunk[3], chunk[4], chunk[5]],
                [chunk[6], chunk[7], chunk[8]],
            ]);
        }
        meshes.push(NamedMesh {
            name,
            triangles: solid,
        });
    }
    Ok(meshes)
}

pub fn step_triangle_count(input: &[u8], options: CadImportOptions) -> Result<usize, SliceError> {
    let meshes = read_step(input, options)?;
    Ok(meshes.iter().map(|mesh| mesh.triangles.len()).sum())
}
