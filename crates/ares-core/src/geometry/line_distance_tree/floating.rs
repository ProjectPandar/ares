//! Native `AABBTreeLines.hpp:165-224,300-345` over `Linef` / `ExtrusionLine`.

use super::NodeKind;

mod build;
mod intersections;
mod query;
mod scalar;

pub(super) use scalar::NativeFloat;

#[derive(Default)]
pub(crate) struct FloatLineDistanceTree<F = f64> {
    lines: Vec<[[F; 2]; 2]>,
    nodes: Vec<Node<F>>,
}

#[derive(Clone, Copy)]
struct Bounds<F> {
    min: [F; 2],
    max: [F; 2],
}

#[derive(Clone, Copy)]
struct Node<F> {
    kind: NodeKind,
    bounds: Bounds<F>,
}

pub(crate) struct FloatLineHit<F = f64> {
    pub(crate) index: usize,
    pub(crate) squared_distance: F,
    pub(crate) point: [F; 2],
}

impl<F: NativeFloat> FloatLineDistanceTree<F> {
    pub(crate) fn new(lines: Vec<[[F; 2]; 2]>) -> Self {
        let nodes = build::build(&lines);
        Self { lines, nodes }
    }

    pub(crate) fn nearest_within(
        &self,
        point: [F; 2],
        squared_limit: F,
    ) -> Option<FloatLineHit<F>> {
        query::nearest(self, point, squared_limit)
    }

    pub(crate) fn any_within_sqrt_le(
        &self,
        point: [F; 2],
        squared_limit: F,
        max_distance: f64,
    ) -> bool {
        query::any_within_sqrt_le(self, point, squared_limit, max_distance)
    }

    /// AABBTreeLines.hpp:361–371: strict-radius primitive query and indexed access.
    pub(crate) fn all_lines_in_radius(&self, point: [F; 2], radius: F) -> Vec<usize> {
        query::radius(self, point, radius * radius)
    }

    pub(crate) fn get_line(&self, index: usize) -> [[F; 2]; 2] {
        self.lines[index]
    }

    pub(crate) fn intersections_sorted(&self, line: [[F; 2]; 2]) -> Vec<([F; 2], usize)> {
        intersections::sorted(self, line)
    }
}
