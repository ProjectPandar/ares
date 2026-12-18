mod principal_components;

use super::{CoordinateScale, Line, Polygon};
use principal_components::{Vec2f, compute_principal_components};

// Single-insert prime growth covers all 6284 quantized angle keys.
const BUCKET_COUNTS: [usize; 10] = [13, 29, 59, 127, 257, 541, 1109, 2357, 5087, 10273];

type Vec2d = (f64, f64);

struct DirectionEntry {
    key: f64,
    normal: Vec2d,
    hash: u64,
    previous: Option<usize>,
    next: Option<usize>,
}

struct DirectionMap {
    entries: Vec<DirectionEntry>,
    buckets: Vec<Option<usize>>,
    head: Option<usize>,
    growth_index: usize,
}

impl DirectionMap {
    fn new() -> Self {
        Self {
            entries: Vec::new(),
            buckets: vec![None; BUCKET_COUNTS[0]],
            head: None,
            growth_index: 1,
        }
    }

    fn insert(&mut self, key: f64, normal: Vec2d) {
        let hash = hash_double(key);
        let old_bucket = bucket(hash, self.buckets.len());
        let mut current = self.buckets[old_bucket];
        while let Some(index) = current {
            let entry = &self.entries[index];
            if bucket(entry.hash, self.buckets.len()) != old_bucket {
                break;
            }
            if entry.key == key {
                return;
            }
            current = entry.next;
        }

        if self.entries.len() + 1 > self.buckets.len() {
            self.rehash();
        }

        let index = self.entries.len();
        self.entries.push(DirectionEntry {
            key,
            normal,
            hash,
            previous: None,
            next: None,
        });
        self.insert_bucket_front(index);
    }

    fn rehash(&mut self) {
        let count = BUCKET_COUNTS[self.growth_index];
        self.growth_index += 1;
        self.buckets.clear();
        self.buckets.resize(count, None);
        let mut current = self.head.take();
        while let Some(index) = current {
            current = self.entries[index].next;
            self.insert_bucket_front(index);
        }
    }

    fn insert_bucket_front(&mut self, index: usize) {
        let bkt = bucket(self.entries[index].hash, self.buckets.len());
        let first = self.buckets[bkt];
        let next = first.or(self.head);
        let previous = first.and_then(|first| self.entries[first].previous);
        self.entries[index].previous = previous;
        self.entries[index].next = next;
        if let Some(previous) = previous {
            self.entries[previous].next = Some(index);
        } else {
            self.head = Some(index);
        }
        if let Some(next) = next {
            self.entries[next].previous = Some(index);
        }
        self.buckets[bkt] = Some(index);
    }

    fn into_direction_costs(self) -> Vec<(Vec2d, f64)> {
        let mut costs = Vec::with_capacity(self.entries.len());
        let mut current = self.head;
        while let Some(index) = current {
            let entry = &self.entries[index];
            costs.push((entry.normal, 0.0));
            current = entry.next;
        }
        costs
    }
}

fn hash_double(value: f64) -> u64 {
    if value == 0.0 {
        return 0;
    }
    // libstdc++'s 64-bit double hash, independent of the Rust host word size.
    const MULTIPLIER: u64 = 0xc6a4_a793_5bd1_e995;
    let data = value.to_bits().wrapping_mul(MULTIPLIER);
    let data = (data ^ (data >> 47)).wrapping_mul(MULTIPLIER);
    let hash = (0xc70f_6907 ^ 8_u64.wrapping_mul(MULTIPLIER)) ^ data;
    let hash = hash.wrapping_mul(MULTIPLIER);
    let hash = (hash ^ (hash >> 47)).wrapping_mul(MULTIPLIER);
    hash ^ (hash >> 47)
}

fn bucket(hash: u64, bucket_count: usize) -> usize {
    (hash % bucket_count as u64) as usize
}

fn normalized_f64(vector: Vec2d) -> Vec2d {
    let z = vector.0 * vector.0 + vector.1 * vector.1;
    if z > 0.0 {
        let norm = z.sqrt();
        (vector.0 / norm, vector.1 / norm)
    } else {
        vector
    }
}

pub(crate) fn detect_bridging_direction(
    floating_edges: &[Line],
    overhang_area: &[Polygon],
    scale: CoordinateScale,
) -> ((f64, f64), f64) {
    if floating_edges.is_empty() {
        let (_, pc2) = compute_principal_components(overhang_area, scale);
        return if pc2 == Vec2f::ZERO {
            ((1.0, 0.0), 0.0)
        } else {
            (pc2.normalized().as_f64(), 0.0)
        };
    }

    let mut directions = DirectionMap::new();
    for line in floating_edges {
        let normal = normalized_f64((
            (line.b.y() - line.a.y()) as f64,
            (-(line.b.x() - line.a.x())) as f64,
        ));
        let quantized_angle = (crate::scalar_math::atan2_f64(normal.1, normal.0) * 1000.0).ceil();
        directions.insert(quantized_angle, normal);
    }

    let mut direction_costs = directions.into_direction_costs();
    for line in floating_edges {
        let line_vector = (
            (line.b.x() - line.a.x()) as f64,
            (line.b.y() - line.a.y()) as f64,
        );
        for (normal, cost) in &mut direction_costs {
            *cost += (line_vector.0 * normal.0 + line_vector.1 * normal.1).abs();
        }
    }

    let mut result_direction = (1.0, 1.0);
    let mut minimum_cost = f64::MAX;
    for (normal, cost) in direction_costs {
        if cost < minimum_cost {
            result_direction = (normal.1, -normal.0);
            minimum_cost = cost;
        }
    }
    (result_direction, minimum_cost)
}
