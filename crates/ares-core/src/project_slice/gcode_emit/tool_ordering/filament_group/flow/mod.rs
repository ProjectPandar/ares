//! Max-flow and min-cost-flow solvers ported from `ToolOrderUtils.cpp`
//! (`MaxFlowSolver`, `MinCostMaxFlow`, `MinFlushFlowSolver`).

mod max_flow;
mod min_cost;

pub(super) use max_flow::MaxFlowSolver;
pub(super) use min_cost::MinFlushFlowSolver;

use std::collections::{BTreeMap, BTreeSet};

/// Coherent constructor parameters for the flow solvers: link/unlink node
/// restrictions and per-node / per-group capacities (empty means unit).
pub(super) struct FlowLimits<'a> {
    pub(super) link: &'a BTreeMap<usize, Vec<usize>>,
    pub(super) unlink: &'a BTreeMap<usize, Vec<usize>>,
    pub(super) u_capacity: &'a [i32],
    pub(super) v_capacity: &'a [i32],
    pub(super) group_capacity: &'a [(BTreeSet<usize>, i32)],
}

pub(super) const INVALID_ID: i32 = -1;
pub(super) const INF: i32 = i32::MAX;
pub(super) const MCMF_MAX_EDGE_COST: i32 = 10_000_000;

pub(super) struct Edge {
    pub(super) from: usize,
    pub(super) to: usize,
    pub(super) capacity: i32,
    pub(super) cost: i32,
    pub(super) flow: i32,
}

impl Edge {
    pub(super) fn new(from: usize, to: usize, capacity: i32, cost: i32) -> Self {
        Self {
            from,
            to,
            capacity,
            cost,
            flow: 0,
        }
    }
}
