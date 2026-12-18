use super::super::mesh::{TriangleMesh, Vec3};

mod build;
mod radius;

#[derive(Clone, Copy)]
struct Bounds {
    min: Vec3,
    max: Vec3,
}

impl Bounds {
    fn from_triangle(mesh: &TriangleMesh, triangle: usize) -> Self {
        let (min, max) = mesh.triangles[triangle].bounds();
        Self { min, max }
    }

    fn union(self, rhs: Self) -> Self {
        Self {
            min: self.min.min(rhs.min),
            max: self.max.max(rhs.max),
        }
    }

    #[inline]
    fn ray_near(self, ray: &Ray, limit: f64) -> Option<f64> {
        let min_f = [
            f64::from(self.min.x),
            f64::from(self.min.y),
            f64::from(self.min.z),
        ];
        let max_f = [
            f64::from(self.max.x),
            f64::from(self.max.y),
            f64::from(self.max.z),
        ];
        let (x0, x1) = if ray.neg_dir[0] {
            (max_f[0], min_f[0])
        } else {
            (min_f[0], max_f[0])
        };
        let mut near = (x0 - ray.origin_f64[0]) * ray.inverse_direction[0];
        let mut far = (x1 - ray.origin_f64[0]) * ray.inverse_direction[0];

        let (y0, y1) = if ray.neg_dir[1] {
            (max_f[1], min_f[1])
        } else {
            (min_f[1], max_f[1])
        };
        let y_near = (y0 - ray.origin_f64[1]) * ray.inverse_direction[1];
        let y_far = (y1 - ray.origin_f64[1]) * ray.inverse_direction[1];
        if near > y_far || y_near > far {
            return None;
        }
        if y_near > near {
            near = y_near;
        }
        if y_far < far {
            far = y_far;
        }

        let (z0, z1) = if ray.neg_dir[2] {
            (max_f[2], min_f[2])
        } else {
            (min_f[2], max_f[2])
        };
        let z_near = (z0 - ray.origin_f64[2]) * ray.inverse_direction[2];
        if z_near > far {
            return None;
        }
        let z_far = (z1 - ray.origin_f64[2]) * ray.inverse_direction[2];
        if near > z_far {
            return None;
        }
        if z_near > near {
            near = z_near;
        }
        if z_far < far {
            far = z_far;
        }
        (near < limit && far > 0.0).then_some(near)
    }
}

#[derive(Clone, Copy)]
struct Node {
    bounds: Bounds,
    /// Branch (`count == 0`): right child index (`left` is `node_index + 1`).
    /// Leaf (`count > 0`): start offset into `triangles`.
    offset: u32,
    count: u32,
}

#[derive(Clone, Copy)]
struct BvhTriangle {
    vertices: [Vec3; 3],
    triangle: u32,
    rank: u32,
}

pub(in crate::project_slice::seam_placement) struct TriangleBvh {
    nodes: Vec<Node>,
    triangles: Vec<BvhTriangle>,
}

impl TriangleBvh {
    pub(in crate::project_slice::seam_placement) fn new(mesh: &TriangleMesh) -> Self {
        let (nodes, triangles) = build::build(mesh);
        Self { nodes, triangles }
    }

    #[inline]
    pub(in crate::project_slice::seam_placement) fn first_hit(
        &self,
        _mesh: &TriangleMesh,
        origin: Vec3,
        direction: Vec3,
    ) -> Option<usize> {
        if self.nodes.is_empty() {
            return None;
        }
        let ray = Ray::new(origin, direction);
        self.nodes[0].bounds.ray_near(&ray, f64::INFINITY)?;
        let mut state = FirstHitState::new();
        let mut cur = 0_usize;
        loop {
            if let Some(child) = self.step_first_hit_node(cur, &ray, &mut state) {
                cur = child;
            } else if let Some(popped) = state.pop_next() {
                cur = popped;
            } else {
                break;
            }
        }
        (state.best_rank != u32::MAX).then_some(state.best_tri as usize)
    }

    #[inline]
    fn step_first_hit_node(
        &self,
        cur: usize,
        ray: &Ray,
        state: &mut FirstHitState,
    ) -> Option<usize> {
        let node = &self.nodes[cur];
        if node.count > 0 {
            let start = node.offset as usize;
            state.visit_leaf(&self.triangles[start..start + node.count as usize], ray);
            return None;
        }
        let left_idx = cur + 1;
        let right_idx = node.offset as usize;
        let left_near = self.nodes[left_idx].bounds.ray_near(ray, state.prune_limit);
        let right_near = self.nodes[right_idx]
            .bounds
            .ray_near(ray, state.prune_limit);
        match (left_near, right_near) {
            (Some(ln), Some(rn)) if ln <= rn => {
                state.push(right_idx as u32, rn);
                Some(left_idx)
            }
            (Some(ln), Some(_)) => {
                state.push(left_idx as u32, ln);
                Some(right_idx)
            }
            (Some(_), None) => Some(left_idx),
            (None, Some(_)) => Some(right_idx),
            (None, None) => None,
        }
    }

    /// `AABBTreeIndirect.hpp:755-787`: reuse hits and traverse only intersected nodes.
    pub(in crate::project_slice::seam_placement) fn all_hits(
        &self,
        _mesh: &TriangleMesh,
        origin: Vec3,
        direction: Vec3,
        hits: &mut Vec<Hit>,
    ) {
        hits.clear();
        if self.nodes.is_empty() {
            return;
        }
        hits.reserve(8);
        let ray = Ray::new(origin, direction);
        all_hits_recursive(self, 0, &ray, hits);
        hits.sort_unstable_by(|left, right| left.distance.total_cmp(&right.distance));
    }
}

#[derive(Clone, Copy)]
struct Ray {
    origin_f64: [f64; 3],
    direction_f64: [f64; 3],
    inverse_direction: [f64; 3],
    neg_dir: [bool; 3],
}

impl Ray {
    #[inline]
    fn new(origin: Vec3, direction: Vec3) -> Self {
        let direction_f64 = to_f64(direction);
        let inverse_direction = [
            direction_f64[0].recip(),
            direction_f64[1].recip(),
            direction_f64[2].recip(),
        ];
        Self {
            origin_f64: to_f64(origin),
            direction_f64,
            inverse_direction,
            neg_dir: [
                inverse_direction[0] < 0.0,
                inverse_direction[1] < 0.0,
                inverse_direction[2] < 0.0,
            ],
        }
    }
}

struct FirstHitState {
    best_dist: f32,
    best_rank: u32,
    best_tri: u32,
    prune_limit: f64,
    stack: [(u32, f64); 64],
    stack_len: usize,
}

impl FirstHitState {
    #[inline]
    fn new() -> Self {
        Self {
            best_dist: f32::INFINITY,
            best_rank: u32::MAX,
            best_tri: 0,
            prune_limit: f64::INFINITY,
            stack: [(0, 0.0); 64],
            stack_len: 0,
        }
    }

    #[inline]
    fn push(&mut self, idx: u32, near: f64) {
        self.stack[self.stack_len] = (idx, near);
        self.stack_len += 1;
    }

    #[inline]
    fn pop_next(&mut self) -> Option<usize> {
        while self.stack_len > 0 {
            self.stack_len -= 1;
            let (idx, near) = self.stack[self.stack_len];
            if near < self.prune_limit {
                return Some(idx as usize);
            }
        }
        None
    }

    #[inline]
    fn visit_leaf(&mut self, triangles: &[BvhTriangle], ray: &Ray) {
        for tri in triangles {
            if let Some(d) = triangle_hit_distance(tri, ray)
                && (d < self.best_dist || (d == self.best_dist && tri.rank < self.best_rank))
            {
                self.best_dist = d;
                self.best_rank = tri.rank;
                self.best_tri = tri.triangle;
                self.prune_limit = f64::from(d.next_up());
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::project_slice::seam_placement) struct Hit {
    pub(in crate::project_slice::seam_placement) triangle: usize,
    distance: f32,
}

fn all_hits_recursive(bvh: &TriangleBvh, node_index: usize, ray: &Ray, hits: &mut Vec<Hit>) {
    let node = &bvh.nodes[node_index];
    if node.bounds.ray_near(ray, f64::INFINITY).is_none() {
        return;
    }
    if node.count > 0 {
        let start = node.offset as usize;
        let end = start + node.count as usize;
        for tri in &bvh.triangles[start..end] {
            if let Some(distance) = triangle_hit_distance(tri, ray) {
                hits.push(Hit {
                    triangle: tri.triangle as usize,
                    distance,
                });
            }
        }
        return;
    }
    let right = node.offset as usize;
    all_hits_recursive(bvh, node_index + 1, ray, hits);
    all_hits_recursive(bvh, right, ray, hits);
}

#[inline]
fn triangle_hit_distance(tri: &BvhTriangle, ray: &Ray) -> Option<f32> {
    let a = to_f64(tri.vertices[0]);
    let edge_one = sub(to_f64(tri.vertices[1]), a);
    let edge_two = sub(to_f64(tri.vertices[2]), a);
    let p = cross(ray.direction_f64, edge_two);
    let determinant = dot(edge_one, p);
    if determinant > 0.000_001 {
        let offset = sub(ray.origin_f64, a);
        let u = dot(offset, p);
        if u < 0.0 || u > determinant {
            return None;
        }
        let q = cross(offset, edge_one);
        let v = dot(ray.direction_f64, q);
        if v < 0.0 || u + v > determinant {
            return None;
        }
        let distance = dot(edge_two, q) / determinant;
        (distance > 0.0).then_some(distance as f32)
    } else if determinant < -0.000_001 {
        let offset = sub(ray.origin_f64, a);
        let u = dot(offset, p);
        if u > 0.0 || u < determinant {
            return None;
        }
        let q = cross(offset, edge_one);
        let v = dot(ray.direction_f64, q);
        if v > 0.0 || u + v < determinant {
            return None;
        }
        let distance = dot(edge_two, q) / determinant;
        (distance > 0.0).then_some(distance as f32)
    } else {
        None
    }
}

#[inline]
fn to_f64(value: Vec3) -> [f64; 3] {
    [f64::from(value.x), f64::from(value.y), f64::from(value.z)]
}

#[inline]
fn sub(left: [f64; 3], right: [f64; 3]) -> [f64; 3] {
    [left[0] - right[0], left[1] - right[1], left[2] - right[2]]
}

#[inline]
fn dot(left: [f64; 3], right: [f64; 3]) -> f64 {
    left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
}

#[inline]
fn cross(left: [f64; 3], right: [f64; 3]) -> [f64; 3] {
    [
        left[1] * right[2] - left[2] * right[1],
        left[2] * right[0] - left[0] * right[2],
        left[0] * right[1] - left[1] * right[0],
    ]
}
