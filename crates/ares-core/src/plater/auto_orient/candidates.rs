use super::mesh::{Facet, Mesh};
use crate::geometry::mesh_normals::{dot, sub};
use std::collections::HashMap;

/// `Orient.cpp:281-344`; insertion-order groups and stable ranking per the ARD.
pub(super) fn directions(mesh: &Mesh) -> Vec<[f32; 3]> {
    let mut directions = vec![[0., 0., -1.]];
    add_groups(&mut directions, &mesh.facets, 10);
    add_groups(&mut directions, &mesh.hull, 14);
    const Q: f32 = std::f32::consts::FRAC_1_SQRT_2;
    directions.extend([
        [0., 0., -1.],
        [Q, 0., -Q],
        [0., Q, -Q],
        [-Q, 0., -Q],
        [0., -Q, -Q],
        [1., 0., 0.],
        [Q, Q, 0.],
        [0., 1., 0.],
        [-Q, Q, 0.],
        [-1., 0., 0.],
        [-Q, -Q, 0.],
        [0., -1., 0.],
        [Q, -Q, 0.],
        [Q, 0., Q],
        [0., Q, Q],
        [-Q, 0., Q],
        [0., -Q, Q],
        [0., 0., 1.],
    ]);
    let mut unique = Vec::with_capacity(directions.len());
    for direction in directions {
        if dot(direction, direction) == 0.
            || unique.iter().any(|&prior| {
                let delta = sub(prior, direction);
                dot(delta, delta)
                    <= 1e-7_f32.powi(2) * dot(prior, prior).min(dot(direction, direction))
            })
        {
            continue;
        }
        unique.push(direction);
    }
    unique
        .into_iter()
        .map(|direction| direction.map(|v| -v))
        .collect()
}
fn add_groups(directions: &mut Vec<[f32; 3]>, facets: &[Facet], count: usize) {
    let mut indices = HashMap::new();
    let mut order = Vec::new();
    let mut groups: Vec<(f32, f32, [f32; 3])> = Vec::new();
    for facet in facets {
        let key = facet.normal.map(|v| (v * 1000.).floor() as i32);
        let index = *indices.entry(key).or_insert_with(|| {
            groups.push((0., 0., [0.; 3]));
            order.push(key);
            groups.len() - 1
        });
        let group = &mut groups[index];
        group.0 += facet.area;
        if facet.area > group.1 {
            group.1 = facet.area;
            group.2 = facet.normal;
        }
    }
    let iteration = unordered_order(
        &order
            .iter()
            .map(|key| {
                let coordinate = |value: i32| {
                    let quantized = value as f32 / 1000.;
                    ((quantized * 100. + 100.) as i64) as usize
                };
                coordinate(key[0]) + coordinate(key[1]) * 101 + coordinate(key[2]) * 10221
            })
            .collect::<Vec<_>>(),
    );
    let mut ranked: Vec<(f32, [f32; 3])> = iteration
        .into_iter()
        .map(|index| (groups[index].0, groups[index].2))
        .collect();
    // libstdc++ std::sort with equal areas keeps insertion-sort order for
    // these small direction tables (Orient.cpp:308).
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    directions.extend(ranked.into_iter().take(count).map(|group| group.1));
}

/// Iteration order of libstdc++ `std::unordered_map` after inserting keys
/// with the supplied hashes (Orient.cpp:125-127,283-308).
pub(super) fn unordered_order(hashes: &[usize]) -> Vec<usize> {
    let mut table = LibstdcxxHash::new();
    for &hash in hashes {
        table.insert(hash);
    }
    table.order()
}

struct RehashState {
    previous: Option<(usize, usize)>,
    check_bucket: bool,
    begin_bucket: usize,
}

struct LibstdcxxHash {
    buckets: Vec<Option<usize>>,
    next: Vec<Option<usize>>,
    head: Option<usize>,
    hashes: Vec<usize>,
}

const BEFORE_BEGIN: usize = usize::MAX;

impl LibstdcxxHash {
    fn new() -> Self {
        Self {
            buckets: Vec::new(),
            next: Vec::new(),
            head: None,
            hashes: Vec::new(),
        }
    }
    fn next_prime(mut candidate: usize) -> usize {
        loop {
            if candidate >= 2
                && (2..=(candidate as f64).sqrt() as usize).all(|d| !candidate.is_multiple_of(d))
            {
                return candidate;
            }
            candidate += 1;
        }
    }
    fn insert(&mut self, hash: usize) {
        if self.hashes.len() == self.buckets.len() {
            let next_count = if self.buckets.is_empty() {
                13
            } else {
                Self::next_prime(self.buckets.len() * 2)
            };
            self.rehash(next_count);
        }
        let b = hash % self.buckets.len();
        let node = self.next.len();
        self.next.push(None);
        self.hashes.push(hash);
        if self.buckets[b].is_some() {
            self.insert_after_bucket(b, node);
        } else {
            self.insert_new_bucket(b, node);
        }
    }
    fn insert_after_bucket(&mut self, bucket: usize, node: usize) {
        let ptr = self.buckets[bucket].unwrap();
        if ptr == BEFORE_BEGIN {
            self.next[node] = self.head;
            self.head = Some(node);
        } else {
            self.next[node] = self.next[ptr];
            self.next[ptr] = Some(node);
        }
    }
    fn insert_new_bucket(&mut self, bucket: usize, node: usize) {
        self.next[node] = self.head;
        self.head = Some(node);
        if let Some(next) = self.next[node] {
            let next_bucket = self.hashes[next] % self.buckets.len();
            self.buckets[next_bucket] = Some(node);
        }
        self.buckets[bucket] = Some(BEFORE_BEGIN);
    }
    fn rehash(&mut self, count: usize) {
        let old_head = self.head;
        let old_next = std::mem::take(&mut self.next);
        let old_hashes = std::mem::take(&mut self.hashes);
        self.buckets = vec![None; count];
        self.head = None;
        self.next = vec![None; old_hashes.len()];
        self.hashes = old_hashes.clone();
        let mut state = RehashState {
            previous: None,
            check_bucket: false,
            begin_bucket: 0,
        };
        let mut p = old_head;
        while let Some(node) = p {
            let next_old = old_next[node];
            let b = old_hashes[node] % count;
            self.rehash_insert(node, b, &mut state);
            state.previous = Some((node, b));
            p = next_old;
        }
    }
    fn rehash_insert(&mut self, node: usize, bucket: usize, state: &mut RehashState) {
        if let Some((prev_node, prev_bucket)) = state.previous
            && prev_bucket == bucket
        {
            self.next[node] = self.next[prev_node];
            self.next[prev_node] = Some(node);
            state.check_bucket = true;
            return;
        }
        if state.check_bucket {
            self.fix_previous_bucket(state.previous);
        }
        state.check_bucket = false;
        if self.buckets[bucket].is_none() {
            let had_head = self.head.is_some();
            self.next[node] = self.head;
            self.head = Some(node);
            self.buckets[bucket] = Some(BEFORE_BEGIN);
            if had_head {
                self.buckets[state.begin_bucket] = Some(node);
            }
            state.begin_bucket = bucket;
        } else {
            self.insert_after_bucket(bucket, node);
        }
    }
    fn fix_previous_bucket(&mut self, previous: Option<(usize, usize)>) {
        let Some((prev_node, prev_bucket)) = previous else {
            return;
        };
        let Some(next_node) = self.next[prev_node] else {
            return;
        };
        let next_bucket = self.hashes[next_node] % self.buckets.len();
        if next_bucket != prev_bucket {
            self.buckets[next_bucket] = Some(prev_node);
        }
    }
    fn order(&self) -> Vec<usize> {
        let mut result = Vec::new();
        let mut p = self.head;
        while let Some(node) = p {
            result.push(node);
            p = self.next[node];
        }
        result
    }
}
