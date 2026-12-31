//! Closed-solid mesh booleans behind one Ares boundary.
//!
//! `boolean_pair` serves the mesh-boolean gizmo; `evaluate` serves the ordered
//! CSG stack used by export/merge. The engine is single-threaded and its
//! output is converted back to `IndexedTriangleSet` at the boundary.

mod convert;
mod stack;
mod types;

pub(crate) use types::{BooleanError, BooleanOp, BooleanPart, BooleanResult, BooleanStackOp};

/// Applies one boolean operation to two closed meshes.
pub(crate) fn boolean_pair(
    a: &crate::IndexedTriangleSet,
    b: &crate::IndexedTriangleSet,
    op: BooleanOp,
) -> Result<BooleanResult, BooleanError> {
    if a.indices.is_empty() || b.indices.is_empty() {
        return Err(BooleanError::Empty);
    }
    let a = convert::to_manifold(a, crate::Transform3d::IDENTITY)?;
    let b = convert::to_manifold(b, crate::Transform3d::IDENTITY)?;
    let result = convert::operate(&a, &b, op)?;
    Ok(BooleanResult {
        mesh: convert::from_manifold(&result)?,
    })
}

/// Applies an ordered CSG stack; `Push`/`Pop` carry the operation of the
/// enclosing expression as in `CSGMesh.hpp`.
pub(crate) fn evaluate(parts: &[BooleanPart]) -> Result<BooleanResult, BooleanError> {
    let mesh = stack::evaluate(parts)?;
    Ok(BooleanResult { mesh })
}
