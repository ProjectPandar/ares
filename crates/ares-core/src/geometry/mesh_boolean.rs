//! Closed-solid mesh booleans behind one Ares boundary.
//!
//! `boolean_pair` serves the mesh-boolean gizmo; `evaluate` serves the ordered
//! CSG stack used by export/merge. The engine is single-threaded and its
//! output is converted back to `IndexedTriangleSet` at the boundary.

mod convert;
mod stack;
mod types;

pub(crate) use types::{BooleanError, BooleanOp, BooleanPart, BooleanResult};

/// Applies one boolean operation to two closed meshes.
pub(crate) fn boolean_pair(
    a: &crate::IndexedTriangleSet,
    b: &crate::IndexedTriangleSet,
    op: BooleanOp,
) -> Result<BooleanResult, BooleanError> {
    if a.indices.is_empty() || b.indices.is_empty() {
        return Err(BooleanError::Empty);
    }
    let parts = [
        BooleanPart {
            mesh: a.clone(),
            transform: crate::Transform3d::IDENTITY,
            op: BooleanOp::Union,
            stack: types::BooleanStackOp::Continue,
        },
        BooleanPart {
            mesh: b.clone(),
            transform: crate::Transform3d::IDENTITY,
            op,
            stack: types::BooleanStackOp::Continue,
        },
    ];
    evaluate(&parts)
}

/// Applies an ordered CSG stack; `Push`/`Pop` carry the operation of the
/// enclosing expression as in `CSGMesh.hpp`.
pub(crate) fn evaluate(parts: &[BooleanPart]) -> Result<BooleanResult, BooleanError> {
    let mesh = stack::evaluate(parts)?;
    Ok(BooleanResult { mesh })
}
