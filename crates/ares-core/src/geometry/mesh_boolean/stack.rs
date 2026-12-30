use manifold_rust::manifold::Manifold;
use manifold_rust::types::BooleanEngine;

use super::convert;
use super::types::{BooleanError, BooleanOp, BooleanPart, BooleanStackOp, IndexedTriangleSet};

type Frame = (Option<Manifold>, BooleanOp);

pub(super) fn evaluate(parts: &[BooleanPart]) -> Result<IndexedTriangleSet, BooleanError> {
    if parts.is_empty() {
        return Err(BooleanError::Empty);
    }
    let mut current: Option<Manifold> = None;
    let mut frames: Vec<Frame> = Vec::new();
    for part in parts {
        let mesh = if part.mesh.is_empty() {
            None
        } else {
            Some(convert::to_manifold(&part.mesh, part.transform)?)
        };
        match part.stack {
            BooleanStackOp::Continue => {
                current = combine(current, mesh, part.op)?;
            }
            BooleanStackOp::Push => {
                let outer = current.take();
                frames.push((outer, part.op));
                current = mesh;
            }
            BooleanStackOp::Pop => {
                current = combine(current, mesh, part.op)?;
                let Some((outer, op)) = frames.pop() else {
                    return Err(BooleanError::Engine);
                };
                current = combine(outer, current, op)?;
            }
        }
    }
    if !frames.is_empty() {
        return Err(BooleanError::Engine);
    }
    let Some(result) = current else {
        return Err(BooleanError::Empty);
    };
    convert::from_manifold(&result)
}

fn combine(
    current: Option<Manifold>,
    part: Option<Manifold>,
    op: BooleanOp,
) -> Result<Option<Manifold>, BooleanError> {
    let Some(part) = part else {
        return Ok(current);
    };
    let Some(current) = current else {
        return Ok(Some(part));
    };
    let result = current.boolean_with_engine(&part, convert::op_type(op), BooleanEngine::Auto);
    match result.status() {
        manifold_rust::types::Error::NoError => Ok(Some(result)),
        manifold_rust::types::Error::NotClosed => Err(BooleanError::NotClosed),
        manifold_rust::types::Error::NotManifold => Err(BooleanError::NotManifold),
        _ => Err(BooleanError::Engine),
    }
}
