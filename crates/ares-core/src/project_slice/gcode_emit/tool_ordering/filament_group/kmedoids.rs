//! `KMediods` PAM clustering (`FilamentGroup.cpp:418-462,628-953`): seeded
//! centre initialisation, min-flush assignment, and swap improvement scored
//! by the same full evaluation as enumeration. The restart budget is fixed
//! (see `ard-filament-group-kmedoids.md`).

use super::context::Context;
use super::enumeration::{Memory, Remembered, calc_one_change_budget};
use super::flow::{FlowLimits, INVALID_ID, MaxFlowSolver, MinFlushFlowSolver};
use super::sequence;
use crate::slicer_context::Mt19937;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_CLUSTER_SIZE: i32 = 16;
const MAX_RESTARTS: usize = 30;
const MCMF_MAX_EDGE_COST: f32 = 10_000_000.0;

pub(super) fn solve(context: &Context, unplaceable: &[BTreeSet<usize>]) -> Vec<usize> {
    let distances = FlushDistances::new(context);
    let groups = cluster_groups(context);
    let nozzle_to_extruder = nozzle_to_extruder(&groups, context.nozzle_groups.len());
    let mut clustering = Clustering {
        context,
        distances: &distances,
        groups: &groups,
        nozzle_to_extruder: &nozzle_to_extruder,
        unplaceable,
        memory: Memory::default(),
        one_change_budget: calc_one_change_budget(context),
    };
    let labels = clustering.run();
    let mut map = vec![context.master_seed(); context.total];
    for (index, &id) in context.used.iter().enumerate() {
        map[id] = labels[index];
    }
    map
}

fn cluster_groups(context: &Context) -> Vec<(BTreeSet<usize>, i32)> {
    let mut heads: Vec<usize> = context
        .nozzle_groups
        .iter()
        .map(|nozzle| nozzle.extruder)
        .collect();
    heads.sort_unstable();
    heads.dedup();
    let mut groups = Vec::new();
    for head in heads {
        let size = if context.manual_multi_nozzle {
            i32::MAX
        } else {
            context.capacity[head] as i32
        };
        let set = context
            .nozzle_groups
            .iter()
            .filter(|nozzle| nozzle.extruder == head)
            .map(|nozzle| nozzle.group_id)
            .collect();
        groups.push((set, size));
    }
    groups
}

fn nozzle_to_extruder(groups: &[(BTreeSet<usize>, i32)], count: usize) -> Vec<usize> {
    let mut mapping = vec![0_usize; count];
    for (position, (set, _)) in groups.iter().enumerate() {
        for &nozzle in set {
            mapping[nozzle] = position;
        }
    }
    mapping
}

struct FlushDistances {
    matrix: Vec<Vec<Vec<f32>>>,
}

type CountMatrix = Vec<Vec<i32>>;

fn pair_counts(context: &Context) -> CountMatrix {
    let n = context.used.len();
    let mut count = vec![vec![0_i32; n]; n];
    for layer in &context.layers {
        add_layer_pairs(&context.used, layer, &mut count);
    }
    count
}

fn add_layer_pairs(used: &[usize], layer: &[usize], count: &mut CountMatrix) {
    for (pos1, &first) in layer.iter().enumerate() {
        let Ok(idx1) = used.binary_search(&first) else {
            continue;
        };
        for &second in &layer[pos1 + 1..] {
            let Ok(idx2) = used.binary_search(&second) else {
                continue;
            };
            count[idx1][idx2] += 1;
            count[idx2][idx1] += 1;
        }
    }
}

fn distance_row(flush: &[Vec<f32>], used: &[usize], count: &CountMatrix, i: usize) -> Vec<f32> {
    let mut row = Vec::with_capacity(used.len());
    for j in 0..used.len() {
        if i == j {
            row.push(0.0);
            continue;
        }
        let a = f64::from(flush[used[i]][used[j]]);
        let b = f64::from(flush[used[j]][used[i]]);
        let weighted = a.max(b) * 0.65 + a.min(b) * 0.35;
        row.push((weighted * f64::from(count[i][j].max(1))) as f32);
    }
    row
}

impl FlushDistances {
    fn new(context: &Context) -> Self {
        let count = pair_counts(context);
        let matrix = context
            .matrices
            .iter()
            .map(|flush| {
                (0..context.used.len())
                    .map(|i| distance_row(flush, &context.used, &count, i))
                    .collect()
            })
            .collect();
        Self { matrix }
    }

    fn get(&self, idx_a: usize, idx_b: usize, extruder: usize) -> f32 {
        self.matrix[extruder][idx_a][idx_b]
    }
}

struct Clustering<'a> {
    context: &'a Context,
    distances: &'a FlushDistances,
    groups: &'a [(BTreeSet<usize>, i32)],
    nozzle_to_extruder: &'a [usize],
    unplaceable: &'a [BTreeSet<usize>],
    memory: Memory,
    one_change_budget: f64,
}

impl Clustering<'_> {
    fn run(&mut self) -> Vec<usize> {
        let n = self.context.used.len();
        let mut best_labels = vec![self.context.master_seed(); n];
        let mut best_cost = f64::MAX;
        for seed in 0..MAX_RESTARTS {
            let mut centers = self.init_centers(seed);
            let mut labels = self.assign(&centers);
            let mut cost = self.evaluate(&labels);
            self.remember(&labels, cost);
            while let Some((cluster, elem)) = self.best_swap(&centers, cost) {
                centers[cluster] = elem as i32;
                labels = self.assign(&centers);
                cost = self.evaluate(&labels);
                self.remember(&labels, cost);
            }
            if cost < best_cost {
                best_cost = cost;
                best_labels.clone_from(&labels);
            }
        }
        best_labels
    }

    fn remember(&mut self, labels: &[usize], cost: f64) {
        self.memory.remember(
            Remembered {
                labels: labels.to_vec(),
                score: cost,
                preference: 1,
            },
            self.one_change_budget,
        );
    }

    fn best_swap(&self, centers: &[i32], cost: f64) -> Option<(usize, usize)> {
        let mut best_cost = cost;
        let mut best = None;
        for cluster in 0..centers.len() {
            if let Some((found_cost, pair)) = self.best_in_cluster(centers, cluster, best_cost) {
                best_cost = found_cost;
                best = Some(pair);
            }
        }
        best
    }

    fn best_in_cluster(
        &self,
        centers: &[i32],
        cluster: usize,
        limit: f64,
    ) -> Option<(f64, (usize, usize))> {
        if centers[cluster] == -1 {
            return None;
        }
        let mut best_cost = limit;
        let mut best = None;
        for elem in 0..self.context.used.len() {
            if let Some(cost) = self.swap_cost(centers, cluster, elem, best_cost) {
                best_cost = cost;
                best = Some((cost, (cluster, elem)));
            }
        }
        best
    }

    fn swap_cost(&self, centers: &[i32], cluster: usize, elem: usize, limit: f64) -> Option<f64> {
        if centers.contains(&(elem as i32)) || self.unplaceable[elem].contains(&cluster) {
            return None;
        }
        let mut tmp = centers.to_vec();
        tmp[cluster] = elem as i32;
        let labels = self.assign(&tmp);
        let cost = self.evaluate(&labels);
        (cost < limit).then_some(cost)
    }

    fn evaluate(&self, labels: &[usize]) -> f64 {
        let mut map = vec![self.context.master_seed(); self.context.total];
        for (index, &id) in self.context.used.iter().enumerate() {
            map[id] = labels[index];
        }
        sequence::score_multi_nozzle(self.context, &map)
    }

    fn unlink_map(&self) -> BTreeMap<usize, Vec<usize>> {
        self.unplaceable
            .iter()
            .enumerate()
            .filter(|(_, set)| !set.is_empty())
            .map(|(index, set)| (index, set.iter().copied().collect()))
            .collect()
    }

    fn init_centers(&self, seed: usize) -> Vec<i32> {
        let n = self.context.used.len();
        let k = self.context.nozzle_groups.len();
        let mut l_nodes: Vec<i32> = (0..n as i32).collect();
        let mut rng = Mt19937::new(seed as u32);
        rng.shuffle(&mut l_nodes);
        let mut transfer = vec![0_usize; n];
        for (position, &value) in l_nodes.iter().enumerate() {
            transfer[value as usize] = position;
        }
        let mut shuffled: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (index, set) in self.unplaceable.iter().enumerate() {
            if !set.is_empty() {
                shuffled.insert(transfer[index], set.iter().copied().collect());
            }
        }
        let r_nodes: Vec<i32> = (0..k as i32).collect();
        let empty: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        let limits = FlowLimits {
            link: &empty,
            unlink: &shuffled,
            u_capacity: &[],
            v_capacity: &[],
            group_capacity: &[],
        };
        let mut solver = MaxFlowSolver::new(&l_nodes, &r_nodes, limits);
        let ret = solver.solve();
        let mut centers = vec![-1_i32; k];
        for (idx, &matched) in ret.iter().enumerate() {
            if matched != INVALID_ID {
                centers[matched as usize] = l_nodes[idx];
            }
        }
        centers
    }

    fn have_enough_size(&self) -> bool {
        let n = self.context.used.len() as i64;
        let cluster_sum = i64::from(DEFAULT_CLUSTER_SIZE) * self.context.nozzle_groups.len() as i64;
        let group_sum: i64 = self.groups.iter().map(|(_, size)| i64::from(*size)).sum();
        cluster_sum >= n && group_sum >= n
    }

    fn distance_row(&self, centers: &[i32], i: usize) -> Vec<f32> {
        let mut row = Vec::with_capacity(centers.len());
        for (j, &center) in centers.iter().enumerate() {
            if center == -1 {
                row.push(MCMF_MAX_EDGE_COST);
            } else {
                row.push(
                    self.distances
                        .get(i, center as usize, self.nozzle_to_extruder[j]),
                );
            }
        }
        row
    }

    fn fallback(&self, idx: usize) -> usize {
        if self.unplaceable[idx].is_empty() {
            return self.context.master_seed();
        }
        (0..self.context.nozzle_groups.len())
            .find(|nid| !self.unplaceable[idx].contains(nid))
            .unwrap_or(self.context.master_seed())
    }

    fn assign(&self, centers: &[i32]) -> Vec<usize> {
        let n = self.context.used.len();
        let k = centers.len();
        let distance: Vec<Vec<f32>> = (0..n).map(|i| self.distance_row(centers, i)).collect();
        let l_nodes: Vec<i32> = (0..n as i32).collect();
        let r_nodes: Vec<i32> = (0..k as i32).collect();
        let (r_capacity, r_group) = if self.have_enough_size() {
            (vec![DEFAULT_CLUSTER_SIZE; k], self.groups.to_vec())
        } else {
            (vec![n as i32; k], Vec::new())
        };
        let l_capacity = vec![1; n];
        let empty: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        let limits = FlowLimits {
            link: &empty,
            unlink: &self.unlink_map(),
            u_capacity: &l_capacity,
            v_capacity: &r_capacity,
            group_capacity: &r_group,
        };
        let mut solver = MinFlushFlowSolver::new(&distance, &l_nodes, &r_nodes, limits);
        let ret = solver.solve();
        let mut labels = vec![-1_i32; n];
        for (idx, &matched) in ret.iter().enumerate() {
            if matched != INVALID_ID {
                labels[l_nodes[idx] as usize] = r_nodes[matched as usize];
            }
        }
        for (idx, label) in labels.iter_mut().enumerate() {
            if *label == -1 {
                *label = self.fallback(idx) as i32;
            }
        }
        labels.into_iter().map(|label| label as usize).collect()
    }
}
