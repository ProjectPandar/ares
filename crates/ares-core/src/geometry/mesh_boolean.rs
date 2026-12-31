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
            mesh: a,
            transform: crate::Transform3d::IDENTITY,
            op: BooleanOp::Union,
            stack: types::BooleanStackOp::Continue,
        },
        BooleanPart {
            mesh: b,
            transform: crate::Transform3d::IDENTITY,
            op,
            stack: types::BooleanStackOp::Continue,
        },
    ];
    evaluate(&parts)
}

/// Applies an ordered CSG stack; `Push`/`Pop` carry the operation of the
/// enclosing expression as in `CSGMesh.hpp`.
pub(crate) fn evaluate(parts: &[BooleanPart<'_>]) -> Result<BooleanResult, BooleanError> {
    let mesh = stack::evaluate(parts)?;
    Ok(BooleanResult { mesh })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn triangle_mesh() -> crate::IndexedTriangleSet {
        crate::IndexedTriangleSet {
            vertices: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            indices: vec![[0, 1, 2]],
        }
    }

    #[test]
    fn boolean_parts_borrow_the_input_meshes() {
        let a = triangle_mesh();
        let b = triangle_mesh();
        let parts = [
            BooleanPart {
                mesh: &a,
                transform: crate::Transform3d::IDENTITY,
                op: BooleanOp::Union,
                stack: types::BooleanStackOp::Continue,
            },
            BooleanPart {
                mesh: &b,
                transform: crate::Transform3d::IDENTITY,
                op: BooleanOp::Union,
                stack: types::BooleanStackOp::Continue,
            },
        ];
        assert!(std::ptr::eq(parts[0].mesh, &a));
        assert!(std::ptr::eq(parts[1].mesh, &b));
    }
}
