use manifold_rust::manifold::Manifold;
use manifold_rust::types::BooleanEngine;

use super::convert;
use super::types::{BooleanError, BooleanOp, BooleanPart, BooleanStackOp};

type Frame = (Option<Manifold>, BooleanOp);

pub(super) fn evaluate(parts: &[BooleanPart]) -> Result<crate::IndexedTriangleSet, BooleanError> {
    if parts.is_empty() {
        return Err(BooleanError::Empty);
    }
    let mut stack: Vec<Frame> = vec![(None, BooleanOp::Union)];
    for part in parts {
        let mesh = if part.mesh.indices.is_empty() {
            None
        } else {
            Some(convert::to_manifold(&part.mesh, part.transform)?)
        };
        if part.stack == BooleanStackOp::Push {
            stack.push((None, part.op));
        }
        let top = stack.last_mut().expect("the root frame stays");
        top.0 = combine(top.0.take(), mesh, part.op)?;
        if part.stack == BooleanStackOp::Pop {
            if stack.len() < 2 {
                return Err(BooleanError::Engine);
            }
            let (group, popop) = stack.pop().expect("checked above");
            let outer = stack.last_mut().expect("the root frame stays");
            outer.0 = combine(outer.0.take(), group, popop)?;
        }
    }
    if stack.len() != 1 {
        return Err(BooleanError::Engine);
    }
    let Some(result) = stack[0].0.take() else {
        return Ok(crate::IndexedTriangleSet::default());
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
        return Ok(match op {
            BooleanOp::Union => Some(part),
            BooleanOp::Difference | BooleanOp::Intersection => None,
        });
    };
    let result = current.boolean_with_engine(&part, convert::op_type(op), BooleanEngine::Auto);
    match result.status() {
        manifold_rust::types::Error::NoError => Ok(Some(result)),
        manifold_rust::types::Error::NotClosed => Err(BooleanError::NotClosed),
        manifold_rust::types::Error::NotManifold => Err(BooleanError::NotManifold),
        _ => Err(BooleanError::Engine),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{IndexedTriangleSet, Transform3d};

    fn cuboid(min: [f32; 3], max: [f32; 3]) -> IndexedTriangleSet {
        let corner = |index: usize| {
            std::array::from_fn(|axis| {
                if index >> (2 - axis) & 1 == 0 {
                    min[axis]
                } else {
                    max[axis]
                }
            })
        };
        let vertices = (0..8).map(corner).collect();
        let indices = [
            [0, 2, 1],
            [1, 2, 3],
            [4, 5, 6],
            [5, 7, 6],
            [0, 1, 4],
            [1, 5, 4],
            [2, 6, 3],
            [3, 6, 7],
            [0, 4, 2],
            [2, 4, 6],
            [1, 3, 5],
            [3, 7, 5],
        ]
        .into_iter()
        .map(|[a, b, c]| [a, c, b])
        .collect();
        IndexedTriangleSet { vertices, indices }
    }

    fn volume(mesh: &IndexedTriangleSet) -> f64 {
        let mut sum = 0.0;
        for &[a, b, c] in &mesh.indices {
            let p = mesh.vertices[a as usize].map(f64::from);
            let q = mesh.vertices[b as usize].map(f64::from);
            let r = mesh.vertices[c as usize].map(f64::from);
            sum += p[0] * (q[1] * r[2] - q[2] * r[1]) - p[1] * (q[0] * r[2] - q[2] * r[0])
                + p[2] * (q[0] * r[1] - q[1] * r[0]);
        }
        sum / 6.0
    }

    fn part(mesh: IndexedTriangleSet, op: BooleanOp, stack: BooleanStackOp) -> BooleanPart {
        BooleanPart {
            mesh,
            transform: Transform3d::IDENTITY,
            op,
            stack,
        }
    }

    #[test]
    fn negative_part_first_is_not_added() {
        let parts = [
            part(
                cuboid([0.0; 3], [10.0; 3]),
                BooleanOp::Difference,
                BooleanStackOp::Continue,
            ),
            part(
                cuboid([5.0; 3], [15.0; 3]),
                BooleanOp::Union,
                BooleanStackOp::Continue,
            ),
        ];
        let result = evaluate(&parts).unwrap();
        assert!((volume(&result) - 1000.0).abs() < 1e-4);
    }

    #[test]
    fn difference_push_group_first_yields_nothing() {
        let parts = [
            part(
                cuboid([0.0; 3], [10.0; 3]),
                BooleanOp::Difference,
                BooleanStackOp::Push,
            ),
            part(
                cuboid([5.0; 3], [15.0; 3]),
                BooleanOp::Union,
                BooleanStackOp::Pop,
            ),
        ];
        let result = evaluate(&parts).unwrap();
        assert!(result.indices.is_empty());
    }
}
