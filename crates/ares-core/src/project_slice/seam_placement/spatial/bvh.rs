use super::super::mesh::{TriangleMesh, Vec3};

mod build;
mod radius;
mod ray;
#[cfg(test)]
mod tests;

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
}

/// Exact `f64` copy of a node or triangle box for ray queries.
#[derive(Clone, Copy)]
struct RayBounds {
    min: [f64; 3],
    max: [f64; 3],
}

impl RayBounds {
    #[inline]
    fn from_bounds(bounds: Bounds) -> Self {
        Self {
            min: [
                f64::from(bounds.min.x),
                f64::from(bounds.min.y),
                f64::from(bounds.min.z),
            ],
            max: [
                f64::from(bounds.max.x),
                f64::from(bounds.max.y),
                f64::from(bounds.max.z),
            ],
        }
    }

    #[inline]
    fn exact_near(self, ray: &ray::Ray, limit: f64) -> Option<f64> {
        ray::exact_near(self, ray, limit)
    }

    #[inline]
    fn conservative_near(self, ray: &ray::Ray, limit: f64) -> Option<f64> {
        ray::conservative_near(self, ray, limit)
    }
}

#[derive(Clone, Copy)]
struct Node {
    bounds: Bounds,
    ray_bounds: RayBounds,
    /// Branch (`count == 0`): first child index (children are the sibling
    /// pair `offset` and `offset + 1`). Leaf (`count > 0`): start offset into
    /// `triangles`.
    offset: u32,
    count: u32,
}

#[derive(Clone, Copy)]
struct BvhTriangle {
    vertices: [Vec3; 3],
    bounds: Bounds,
    ray_bounds: RayBounds,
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

    #[cfg(test)]
    #[inline]
    pub(in crate::project_slice::seam_placement) fn first_hit(
        &self,
        mesh: &TriangleMesh,
        origin: Vec3,
        direction: Vec3,
    ) -> Option<usize> {
        let mut scratch = FirstHitScratch::new();
        self.first_hit_with_scratch(mesh, origin, direction, &mut scratch)
    }

    #[inline]
    pub(in crate::project_slice::seam_placement) fn first_hit_with_scratch(
        &self,
        _mesh: &TriangleMesh,
        origin: Vec3,
        direction: Vec3,
        scratch: &mut FirstHitScratch,
    ) -> Option<usize> {
        if self.nodes.is_empty() {
            return None;
        }
        let ray = ray::Ray::new(origin, direction);
        self.nodes[0]
            .ray_bounds
            .conservative_near(&ray, f64::INFINITY)?;
        let mut state = FirstHitState::new(&mut scratch.stack);
        let mut current = 0_usize;
        loop {
            if let Some(child) = self.step_first_hit_node(current, &ray, &mut state) {
                current = child;
            } else if let Some(popped) = state.pop_next() {
                current = popped;
            } else {
                break;
            }
        }
        (state.best_rank != u32::MAX).then_some(state.best_tri as usize)
    }

    #[inline]
    fn step_first_hit_node(
        &self,
        current: usize,
        ray: &ray::Ray,
        state: &mut FirstHitState<'_>,
    ) -> Option<usize> {
        let node = &self.nodes[current];
        if node.count > 0 {
            let start = node.offset as usize;
            state.visit_leaf(&self.triangles[start..start + node.count as usize], ray);
            return None;
        }
        let left_index = node.offset as usize;
        let right_index = left_index + 1;
        let left_near = self.nodes[left_index]
            .ray_bounds
            .conservative_near(ray, state.prune_limit);
        let right_near = self.nodes[right_index]
            .ray_bounds
            .conservative_near(ray, state.prune_limit);
        match (left_near, right_near) {
            (Some(left), Some(right)) if left <= right => {
                state.push(right_index, right);
                Some(left_index)
            }
            (Some(left), Some(_)) => {
                state.push(left_index, left);
                Some(right_index)
            }
            (Some(_), None) => Some(left_index),
            (None, Some(_)) => Some(right_index),
            (None, None) => None,
        }
    }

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
        let ray = ray::Ray::new(origin, direction);
        all_hits_recursive(&self.nodes, &self.triangles, 0, &ray, hits);
        hits.sort_unstable_by_key(|left| left.rank);
        hits.sort_unstable_by(|left, right| left.distance.total_cmp(&right.distance));
    }
}

#[derive(Clone, Copy)]
pub(in crate::project_slice::seam_placement) struct Hit {
    pub(in crate::project_slice::seam_placement) triangle: usize,
    distance: f32,
    rank: u32,
}

pub(in crate::project_slice::seam_placement) struct FirstHitScratch {
    stack: [(u32, f64); 96],
}

impl FirstHitScratch {
    #[inline]
    pub(in crate::project_slice::seam_placement) fn new() -> Self {
        Self {
            stack: [(0, 0.0); 96],
        }
    }
}

struct FirstHitState<'a> {
    best_dist: f32,
    best_rank: u32,
    best_tri: u32,
    prune_limit: f64,
    stack: &'a mut [(u32, f64); 96],
    stack_len: usize,
}

impl<'a> FirstHitState<'a> {
    #[inline]
    fn new(stack: &'a mut [(u32, f64); 96]) -> Self {
        Self {
            best_dist: f32::INFINITY,
            best_rank: u32::MAX,
            best_tri: 0,
            prune_limit: f64::INFINITY,
            stack,
            stack_len: 0,
        }
    }

    #[inline]
    fn push(&mut self, index: usize, lower: f64) {
        self.stack[self.stack_len] = (index as u32, lower);
        self.stack_len += 1;
    }

    #[inline]
    fn pop_next(&mut self) -> Option<usize> {
        while self.stack_len > 0 {
            self.stack_len -= 1;
            let (index, lower) = self.stack[self.stack_len];
            if lower < self.prune_limit {
                return Some(index as usize);
            }
        }
        None
    }

    #[inline]
    fn visit_leaf(&mut self, triangles: &[BvhTriangle], ray: &ray::Ray) {
        for triangle in triangles {
            if triangle
                .ray_bounds
                .exact_near(ray, self.prune_limit)
                .is_none()
            {
                continue;
            }
            let Some(distance) = ray::triangle_hit_distance(triangle, ray) else {
                continue;
            };
            if f64::from(distance) < f64::INFINITY
                && (distance < self.best_dist
                    || (distance == self.best_dist && triangle.rank < self.best_rank))
            {
                self.best_dist = distance;
                self.best_rank = triangle.rank;
                self.best_tri = triangle.triangle;
                self.prune_limit = f64::from(distance.next_up());
            }
        }
    }
}

fn all_hits_recursive(
    nodes: &[Node],
    triangles: &[BvhTriangle],
    node_index: usize,
    ray: &ray::Ray,
    hits: &mut Vec<Hit>,
) {
    let node = &nodes[node_index];
    if node
        .ray_bounds
        .conservative_near(ray, f64::INFINITY)
        .is_none()
    {
        return;
    }
    if node.count > 0 {
        let start = node.offset as usize;
        for triangle in &triangles[start..start + node.count as usize] {
            if triangle.ray_bounds.exact_near(ray, f64::INFINITY).is_none() {
                continue;
            }
            if let Some(distance) = ray::triangle_hit_distance(triangle, ray) {
                hits.push(Hit {
                    triangle: triangle.triangle as usize,
                    distance,
                    rank: triangle.rank,
                });
            }
        }
        return;
    }
    let left = node.offset as usize;
    all_hits_recursive(nodes, triangles, left, ray, hits);
    all_hits_recursive(nodes, triangles, left + 1, ray, hits);
}
