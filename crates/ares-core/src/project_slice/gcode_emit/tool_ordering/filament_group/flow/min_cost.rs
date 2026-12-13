//! `MinCostMaxFlow` (`ToolOrderUtils.cpp:134-216`) and `MinFlushFlowSolver`
//! (`ToolOrderUtils.cpp:680-746`): shortest-path augmenting min-cost matching.

use super::{Edge, FlowLimits, INF, INVALID_ID, MCMF_MAX_EDGE_COST};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

type Limits<'a> = &'a BTreeMap<usize, Vec<usize>>;
pub(crate) struct MinCostMaxFlow {
    matrix: Vec<Vec<f32>>,
    l_nodes: Vec<i32>,
    r_nodes: Vec<i32>,
    edges: Vec<Edge>,
    adj: Vec<Vec<usize>>,
    total_nodes: usize,
    source_id: usize,
    sink_id: usize,
}

struct SpfaState {
    dist: Vec<i32>,
    in_queue: Vec<bool>,
    flow: Vec<i32>,
    prev: Vec<usize>,
}

impl MinCostMaxFlow {
    fn new(matrix: Vec<Vec<f32>>, l_nodes: Vec<i32>, r_nodes: Vec<i32>) -> Self {
        let total_nodes = l_nodes.len() + r_nodes.len() + 2;
        Self {
            adj: vec![Vec::new(); total_nodes],
            matrix,
            l_nodes,
            r_nodes,
            edges: Vec::new(),
            total_nodes,
            source_id: total_nodes - 2,
            sink_id: total_nodes - 1,
        }
    }

    fn add_edge(&mut self, from: usize, to: usize, capacity: i32, cost: i32) {
        self.adj[from].push(self.edges.len());
        self.edges.push(Edge::new(from, to, capacity, cost));
        self.adj[to].push(self.edges.len());
        self.edges.push(Edge::new(to, from, 0, -cost));
    }

    fn get_distance(&self, idx_in_left: usize, idx_in_right: usize) -> i32 {
        if self.l_nodes[idx_in_left] == -1 {
            return 0;
        }
        let val =
            self.matrix[self.l_nodes[idx_in_left] as usize][self.r_nodes[idx_in_right] as usize];
        (val as i32).min(MCMF_MAX_EDGE_COST)
    }

    fn relax(
        &mut self,
        state: &mut SpfaState,
        queue: &mut VecDeque<usize>,
        now_at: usize,
        eid: usize,
    ) {
        let (to, capacity, cost, edge_flow) = {
            let e = &self.edges[eid];
            (e.to, e.capacity, e.cost, e.flow)
        };
        if edge_flow < capacity && state.dist[to] > state.dist[now_at] + cost {
            state.dist[to] = state.dist[now_at] + cost;
            state.prev[to] = eid;
            state.flow[to] = state.flow[now_at].min(capacity - edge_flow);
            if !state.in_queue[to] {
                queue.push_back(to);
                state.in_queue[to] = true;
            }
        }
    }

    fn spfa(&mut self, source: usize, sink: usize) -> bool {
        let mut state = SpfaState {
            dist: vec![INF; self.total_nodes],
            in_queue: vec![false; self.total_nodes],
            flow: vec![INF; self.total_nodes],
            prev: vec![0_usize; self.total_nodes],
        };
        let mut queue = VecDeque::new();
        queue.push_back(source);
        state.in_queue[source] = true;
        state.dist[source] = 0;
        while let Some(now_at) = queue.pop_front() {
            state.in_queue[now_at] = false;
            for idx in 0..self.adj[now_at].len() {
                let eid = self.adj[now_at][idx];
                self.relax(&mut state, &mut queue, now_at, eid);
            }
        }
        if state.dist[sink] == INF {
            return false;
        }
        let added = state.flow[sink];
        let mut at = sink;
        while at != source {
            let eid = state.prev[at];
            let from = self.edges[eid].from;
            self.edges[eid].flow += added;
            self.edges[eid ^ 1].flow -= added;
            at = from;
        }
        true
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

    fn solve(&mut self) -> Vec<i32> {
        while self.spfa(self.source_id, self.sink_id) {}
        (0..self.l_nodes.len())
            .map(|u| self.matched_right(u).unwrap_or(INVALID_ID))
            .collect()
    }
}

pub(crate) struct MinFlushFlowSolver {
    solver: MinCostMaxFlow,
}

impl MinFlushFlowSolver {
    pub(crate) fn new(
        matrix: &[Vec<f32>],
        u_nodes: &[i32],
        v_nodes: &[i32],
        limits: FlowLimits<'_>,
    ) -> Self {
        let FlowLimits {
            link: uv_link_limits,
            unlink: uv_unlink_limits,
            u_capacity,
            v_capacity,
            group_capacity: v_group_capacity,
        } = limits;
        let mut solver = MinCostMaxFlow::new(matrix.to_vec(), u_nodes.to_vec(), v_nodes.to_vec());
        solver.resize_for_groups(v_group_capacity.len());
        solver.add_group_edges(u_capacity, v_capacity, v_group_capacity);
        for i in 0..u_nodes.len() {
            solver.add_left_edge(i, uv_link_limits, uv_unlink_limits);
        }
        Self { solver }
    }

    pub(crate) fn solve(&mut self) -> Vec<i32> {
        self.solver.solve()
    }
}

impl MinCostMaxFlow {
    fn resize_for_groups(&mut self, groups: usize) {
        let total = self.l_nodes.len() + self.r_nodes.len() + groups + 2;
        self.total_nodes = total;
        self.source_id = total - 2;
        self.sink_id = total - 1;
        self.adj = vec![Vec::new(); total];
    }

    fn add_group_edges(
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
            self.add_edge(self.source_id, idx, capacity, 0);
        }
        for idx in 0..r_len {
            let capacity = if v_capacity.is_empty() {
                1
            } else {
                v_capacity[idx]
            };
            self.add_edge(l_len + idx, v_node_to[idx], capacity, 0);
        }
        for (idx, (_, capacity)) in v_group_capacity.iter().enumerate() {
            self.add_edge(l_len + r_len + idx, self.sink_id, *capacity, 0);
        }
    }

    fn add_left_edge(
        &mut self,
        i: usize,
        uv_link_limits: &BTreeMap<usize, Vec<usize>>,
        uv_unlink_limits: &BTreeMap<usize, Vec<usize>>,
    ) {
        let l_len = self.l_nodes.len();
        if let Some(link) = uv_link_limits.get(&i) {
            for &r_id in link {
                let cost = self.get_distance(i, r_id);
                self.add_edge(i, l_len + r_id, 1, cost);
            }
            return;
        }
        let unlink = uv_unlink_limits.get(&i);
        for j in 0..self.r_nodes.len() {
            if !unlink.is_some_and(|set| set.contains(&j)) {
                let cost = self.get_distance(i, j);
                self.add_edge(i, l_len + j, 1, cost);
            }
        }
    }
}
