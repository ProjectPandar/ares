//! `MaxFlowSolver` (`ToolOrderUtils.cpp:218-335`): breadth-first augmenting
//! path matching between left and right nodes.

use super::{Edge, FlowLimits, INF, INVALID_ID};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub(crate) struct MaxFlowSolver {
    l_nodes: Vec<i32>,
    r_nodes: Vec<i32>,
    total_nodes: usize,
    source_id: usize,
    sink_id: usize,
    edges: Vec<Edge>,
    adj: Vec<Vec<usize>>,
}

impl MaxFlowSolver {
    pub(crate) fn new(u_nodes: &[i32], v_nodes: &[i32], limits: FlowLimits<'_>) -> Self {
        let FlowLimits {
            link: uv_link_limits,
            unlink: uv_unlink_limits,
            u_capacity,
            v_capacity,
            group_capacity: v_group_capacity,
        } = limits;
        let total_nodes = u_nodes.len() + v_nodes.len() + v_group_capacity.len() + 2;
        let mut solver = Self {
            l_nodes: u_nodes.to_vec(),
            r_nodes: v_nodes.to_vec(),
            total_nodes,
            source_id: total_nodes - 2,
            sink_id: total_nodes - 1,
            edges: Vec::new(),
            adj: vec![Vec::new(); total_nodes],
        };
        solver.add_source_edges(u_capacity, v_capacity, v_group_capacity);
        for i in 0..u_nodes.len() {
            solver.add_left_edges(i, uv_link_limits, uv_unlink_limits);
        }
        solver
    }

    fn add_source_edges(
        &mut self,
        u_capacity: &[i32],
        v_capacity: &[i32],
        v_group_capacity: &[(BTreeSet<usize>, i32)],
    ) {
        let l_len = self.l_nodes.len();
        let r_len = self.r_nodes.len();
        let mut v_node_to = vec![self.sink_id; r_len];
        for (gid, (set, _)) in v_group_capacity.iter().enumerate() {
            for &vid in set {
                v_node_to[vid] = l_len + r_len + gid;
            }
        }
        for idx in 0..l_len {
            let capacity = if u_capacity.is_empty() {
                1
            } else {
                u_capacity[idx]
            };
            self.add_edge(self.source_id, idx, capacity);
        }
        for idx in 0..r_len {
            let capacity = if v_capacity.is_empty() {
                1
            } else {
                v_capacity[idx]
            };
            self.add_edge(l_len + idx, v_node_to[idx], capacity);
        }
        for (idx, (_, capacity)) in v_group_capacity.iter().enumerate() {
            self.add_edge(l_len + r_len + idx, self.sink_id, *capacity);
        }
    }

    fn add_left_edges(
        &mut self,
        i: usize,
        uv_link_limits: &BTreeMap<usize, Vec<usize>>,
        uv_unlink_limits: &BTreeMap<usize, Vec<usize>>,
    ) {
        let l_len = self.l_nodes.len();
        if let Some(link) = uv_link_limits.get(&i) {
            for &r_id in link {
                self.add_edge(i, l_len + r_id, 1);
            }
            return;
        }
        let unlink = uv_unlink_limits.get(&i);
        for j in 0..self.r_nodes.len() {
            if !unlink.is_some_and(|set| set.contains(&j)) {
                self.add_edge(i, l_len + j, 1);
            }
        }
    }

    fn add_edge(&mut self, from: usize, to: usize, capacity: i32) {
        self.adj[from].push(self.edges.len());
        self.edges.push(Edge::new(from, to, capacity, 0));
        self.adj[to].push(self.edges.len());
        self.edges.push(Edge::new(to, from, 0, 0));
    }

    fn bfs(&self, augment: &mut [i32], previous: &mut [usize]) {
        let mut travel = VecDeque::new();
        travel.push_back(self.source_id);
        augment[self.source_id] = INF;
        while let Some(from) = travel.pop_front() {
            self.visit(from, augment, previous, &mut travel);
            if augment[self.sink_id] != 0 {
                break;
            }
        }
    }

    fn visit(
        &self,
        from: usize,
        augment: &mut [i32],
        previous: &mut [usize],
        travel: &mut VecDeque<usize>,
    ) {
        for &eid in &self.adj[from] {
            let edge = &self.edges[eid];
            if augment[edge.to] == 0 && edge.capacity > edge.flow {
                previous[edge.to] = eid;
                augment[edge.to] = augment[from].min(edge.capacity - edge.flow);
                travel.push_back(edge.to);
            }
        }
    }

    fn matched_right(&self, u: usize) -> Option<i32> {
        let l_len = self.l_nodes.len();
        let mut result = None;
        for &eid in &self.adj[u] {
            let edge = &self.edges[eid];
            if edge.flow > 0 && (l_len..l_len + self.r_nodes.len()).contains(&edge.to) {
                result = Some(self.r_nodes[edge.to - l_len]);
            }
        }
        result
    }

    pub(crate) fn solve(&mut self) -> Vec<i32> {
        loop {
            let mut augment = vec![0_i32; self.total_nodes];
            let mut previous = vec![0_usize; self.total_nodes];
            self.bfs(&mut augment, &mut previous);
            if augment[self.sink_id] == 0 {
                break;
            }
            let added = augment[self.sink_id];
            let mut at = self.sink_id;
            while at != self.source_id {
                let eid = previous[at];
                let from = self.edges[eid].from;
                self.edges[eid].flow += added;
                self.edges[eid ^ 1].flow -= added;
                at = from;
            }
        }
        (0..self.l_nodes.len())
            .map(|u| self.matched_right(u).unwrap_or(INVALID_ID))
            .collect()
    }
}
