use super::{Bounds, BvhTriangle, Node, RayBounds, TriangleMesh, Vec3};

#[derive(Clone, Copy)]
struct Input {
    triangle: u32,
    rank: u32,
    bounds: Bounds,
    centroid: Vec3,
}

const LEAF_CAPACITY: usize = 4;
const SAH_BINS: usize = 12;
const MAX_SAH_DEPTH: usize = 40;

#[derive(Clone, Copy)]
struct SahBin {
    bounds: Bounds,
    count: u32,
}

impl SahBin {
    const EMPTY: Self = Self {
        bounds: Bounds {
            min: Vec3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY),
            max: Vec3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY),
        },
        count: 0,
    };

    #[inline]
    fn include(&mut self, bounds: Bounds, add_count: u32) {
        if add_count == 0 {
            return;
        }
        self.bounds = if self.count == 0 {
            bounds
        } else {
            self.bounds.union(bounds)
        };
        self.count += add_count;
    }
}

pub(super) fn build(mesh: &TriangleMesh) -> (Vec<Node>, Vec<BvhTriangle>) {
    let mut input = mesh
        .triangles
        .iter()
        .enumerate()
        .map(|(triangle, value)| Input {
            triangle: triangle as u32,
            rank: 0,
            bounds: Bounds::from_triangle(mesh, triangle),
            centroid: value.centroid(),
        })
        .collect::<Vec<_>>();
    if input.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let right = input.len() - 1;
    let mut next_rank = 0_u32;
    assign_median_ranks(&mut input, 0, right, &mut next_rank);

    let mut nodes = Vec::with_capacity((input.len() / 2 + 2) * 2);
    let mut triangles = Vec::with_capacity(input.len());
    let mut builder = Builder {
        mesh,
        nodes: &mut nodes,
        triangles: &mut triangles,
    };
    builder.build_root(&mut input, 0);
    (nodes, triangles)
}

fn span_bounds(slice: &[Input]) -> Bounds {
    slice[1..]
        .iter()
        .fold(slice[0].bounds, |bounds, value| bounds.union(value.bounds))
}

fn centroid_bounds(slice: &[Input]) -> (Vec3, Vec3) {
    let mut min = slice[0].centroid;
    let mut max = slice[0].centroid;
    for item in &slice[1..] {
        min = min.min(item.centroid);
        max = max.max(item.centroid);
    }
    (min, max)
}

#[inline]
fn half_area(bounds: Bounds) -> f32 {
    let e = bounds.max - bounds.min;
    e.x * e.y + e.y * e.z + e.z * e.x
}

fn split_dimension(bounds: Bounds) -> usize {
    let extent = bounds.max - bounds.min;
    if extent.x >= extent.y && extent.x >= extent.z {
        0
    } else if extent.y >= extent.z {
        1
    } else {
        2
    }
}

/// Assigns the exact pre-order rank that the original median-split BVH produced
/// so equal-distance ray hits break ties identically regardless of SAH topology.
fn assign_median_ranks(input: &mut [Input], left: usize, right: usize, next_rank: &mut u32) {
    let count = right - left + 1;
    if count <= LEAF_CAPACITY {
        order_leaf_exact(input, left, right);
        for item in &mut input[left..=right] {
            item.rank = *next_rank;
            *next_rank += 1;
        }
        return;
    }
    let dimension = split_dimension(span_bounds(&input[left..=right]));
    let center = (left + right) / 2;
    partition(input, dimension, left, right, center);
    assign_median_ranks(input, left, center, next_rank);
    assign_median_ranks(input, center + 1, right, next_rank);
}

fn order_leaf_exact(input: &mut [Input], left: usize, right: usize) {
    if left >= right {
        return;
    }
    let dimension = split_dimension(span_bounds(&input[left..=right]));
    let center = (left + right) / 2;
    partition(input, dimension, left, right, center);
    order_leaf_exact(input, left, center);
    order_leaf_exact(input, center + 1, right);
}

struct Builder<'a> {
    mesh: &'a TriangleMesh,
    nodes: &'a mut Vec<Node>,
    triangles: &'a mut Vec<BvhTriangle>,
}

impl Builder<'_> {
    fn build_root(&mut self, slice: &mut [Input], depth: usize) {
        let bounds = span_bounds(slice);
        self.nodes.push(Node {
            bounds,
            ray_bounds: RayBounds::from_bounds(bounds),
            offset: 0,
            count: 0,
        });
        self.build_at(0, slice, bounds, depth);
    }

    fn build_child(&mut self, node_index: usize, slice: &mut [Input], depth: usize) {
        let bounds = span_bounds(slice);
        self.build_at(node_index, slice, bounds, depth);
    }

    fn build_at(&mut self, node_index: usize, slice: &mut [Input], bounds: Bounds, depth: usize) {
        if slice.len() <= LEAF_CAPACITY {
            let start = self.triangles.len() as u32;
            self.triangles.extend(slice.iter().map(|item| {
                let value = self.mesh.triangles[item.triangle as usize];
                BvhTriangle {
                    vertices: value.vertices,
                    bounds: item.bounds,
                    ray_bounds: RayBounds::from_bounds(item.bounds),
                    triangle: item.triangle,
                    rank: item.rank,
                }
            }));
            self.nodes[node_index] = Node {
                bounds,
                ray_bounds: RayBounds::from_bounds(bounds),
                offset: start,
                count: slice.len() as u32,
            };
            return;
        }
        let mid = if depth < MAX_SAH_DEPTH {
            choose_sah_split(slice, bounds)
        } else {
            None
        };
        let split = if let Some(split) = mid {
            split
        } else {
            let axis = split_dimension(bounds);
            let center = (slice.len() - 1) / 2;
            partition(slice, axis, 0, slice.len() - 1, center);
            center + 1
        };
        let pair = self.nodes.len() as u32;
        let ray_bounds = RayBounds::from_bounds(bounds);
        self.nodes.push(Node {
            bounds,
            ray_bounds,
            offset: 0,
            count: 0,
        });
        self.nodes.push(Node {
            bounds,
            ray_bounds,
            offset: 0,
            count: 0,
        });
        self.nodes[node_index] = Node {
            bounds,
            ray_bounds,
            offset: pair,
            count: 0,
        };
        let (left, right) = slice.split_at_mut(split);
        self.build_child(pair as usize, left, depth + 1);
        self.build_child(pair as usize + 1, right, depth + 1);
    }
}

fn choose_sah_split(slice: &mut [Input], parent_bounds: Bounds) -> Option<usize> {
    let (cmin, cmax) = centroid_bounds(slice);
    let parent_area = half_area(parent_bounds);
    if parent_area <= 0.0 || parent_area.is_nan() {
        return None;
    }
    let mut best_cost = f32::INFINITY;
    let mut best_axis = 0_usize;
    let mut best_bin = 0_usize;

    for axis in 0..3 {
        let lo = cmin.axis(axis);
        let hi = cmax.axis(axis);
        let span = hi - lo;
        if span <= 1e-9 || span.is_nan() {
            continue;
        }
        let scale = SAH_BINS as f32 / span;
        let mut bins = [SahBin::EMPTY; SAH_BINS];
        for item in slice.iter() {
            let b = (((item.centroid.axis(axis) - lo) * scale) as usize).min(SAH_BINS - 1);
            bins[b].include(item.bounds, 1);
        }
        let mut right_area = [0.0_f32; SAH_BINS - 1];
        let mut right_count = [0_u32; SAH_BINS - 1];
        let mut r_box = SahBin::EMPTY;
        for i in (1..SAH_BINS).rev() {
            r_box.include(bins[i].bounds, bins[i].count);
            right_area[i - 1] = if r_box.count > 0 {
                half_area(r_box.bounds)
            } else {
                0.0
            };
            right_count[i - 1] = r_box.count;
        }
        let mut l_box = SahBin::EMPTY;
        for i in 0..SAH_BINS - 1 {
            l_box.include(bins[i].bounds, bins[i].count);
            if l_box.count == 0 || right_count[i] == 0 {
                continue;
            }
            let cost = l_box.count as f32 * half_area(l_box.bounds)
                + right_count[i] as f32 * right_area[i];
            if cost < best_cost {
                best_cost = cost;
                best_axis = axis;
                best_bin = i + 1;
            }
        }
    }
    if !best_cost.is_finite() {
        return None;
    }
    let lo = cmin.axis(best_axis);
    let scale = SAH_BINS as f32 / (cmax.axis(best_axis) - lo);
    let mut i = 0_usize;
    let mut j = slice.len();
    while i < j {
        let b = (((slice[i].centroid.axis(best_axis) - lo) * scale) as usize).min(SAH_BINS - 1);
        if b < best_bin {
            i += 1;
        } else {
            j -= 1;
            slice.swap(i, j);
        }
    }
    (i > 0 && i < slice.len()).then_some(i)
}

fn partition(
    input: &mut [Input],
    dimension: usize,
    mut left: usize,
    mut right: usize,
    target: usize,
) {
    while left < right {
        let center = (left + right) / 2;
        let mut left_value = input[left].centroid.axis(dimension);
        let mut center_value = input[center].centroid.axis(dimension);
        let mut right_value = input[right].centroid.axis(dimension);
        if left_value > center_value {
            input.swap(left, center);
            std::mem::swap(&mut left_value, &mut center_value);
        }
        if left_value > right_value {
            input.swap(left, right);
            right_value = left_value;
        }
        if center_value > right_value {
            input.swap(center, right);
            center_value = right_value;
        }
        let pivot = center_value;
        if right <= left + 2 {
            break;
        }
        let mut first = left;
        let mut last = right - 1;
        input.swap(center, last);
        loop {
            first += 1;
            while input[first].centroid.axis(dimension) < pivot {
                first += 1;
            }
            last -= 1;
            while input[last].centroid.axis(dimension) > pivot && first < last {
                last -= 1;
            }
            if first >= last {
                break;
            }
            input.swap(first, last);
        }
        input.swap(first, right - 1);
        match target.cmp(&first) {
            std::cmp::Ordering::Less => right = first - 1,
            std::cmp::Ordering::Equal => break,
            std::cmp::Ordering::Greater => left = first + 1,
        }
    }
}
