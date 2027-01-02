//! STEP solid mesh transport from the lazy STEP module (ARD-0143).

use ares_core::{NamedMesh, SliceError};

pub(crate) fn step_meshes(
    names_json: &str,
    points: &[f64],
    triangle_counts: &[u32],
) -> Result<Vec<NamedMesh>, SliceError> {
    ares_core::step_meshes_from_parts(names_json, points, triangle_counts)
}
