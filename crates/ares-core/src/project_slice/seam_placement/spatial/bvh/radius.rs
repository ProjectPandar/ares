use super::{Bounds, TriangleBvh, TriangleMesh, Vec3};

impl TriangleBvh {
    pub(in crate::project_slice::seam_placement) fn any_in_radius(
        &self,
        _mesh: &TriangleMesh,
        point: Vec3,
        radius: f32,
    ) -> bool {
        !self.nodes.is_empty() && in_radius(self, 0, point, radius * radius)
    }

    /// `AABBTreeIndirect.hpp:914-925`: any node box intersecting the query box.
    pub(in crate::project_slice::seam_placement) fn any_intersecting_box(
        &self,
        low: Vec3,
        high: Vec3,
    ) -> bool {
        !self.nodes.is_empty() && intersects_box(self, 0, low, high)
    }
}

#[inline]
fn box_offset_squared(bounds: Bounds, point: Vec3) -> f32 {
    (bounds.min - point)
        .max(point - bounds.max)
        .max(Vec3::default())
        .norm_squared()
}

#[inline]
fn bounds_intersect_box(bounds: Bounds, low: Vec3, high: Vec3) -> bool {
    !(bounds.min.x > high.x
        || bounds.max.x < low.x
        || bounds.min.y > high.y
        || bounds.max.y < low.y
        || bounds.min.z > high.z
        || bounds.max.z < low.z)
}

fn intersects_box(bvh: &TriangleBvh, node_index: usize, low: Vec3, high: Vec3) -> bool {
    let node = bvh.nodes[node_index];
    if !bounds_intersect_box(node.bounds, low, high) {
        return false;
    }
    if node.count > 0 {
        let start = node.offset as usize;
        let end = start + node.count as usize;
        return bvh.triangles[start..end]
            .iter()
            .any(|triangle| bounds_intersect_box(triangle.bounds, low, high));
    }
    let left = node.offset as usize;
    intersects_box(bvh, left, low, high) || intersects_box(bvh, left + 1, low, high)
}

fn in_radius(bvh: &TriangleBvh, node_index: usize, point: Vec3, limit: f32) -> bool {
    let node = bvh.nodes[node_index];
    if box_offset_squared(node.bounds, point) > limit {
        return false;
    }
    if node.count > 0 {
        let start = node.offset as usize;
        let end = start + node.count as usize;
        return bvh.triangles[start..end].iter().any(|triangle| {
            if box_offset_squared(triangle.bounds, point) > limit {
                return false;
            }
            distance_squared(triangle.vertices, point) < limit
        });
    }
    let left = node.offset as usize;
    in_radius(bvh, left, point, limit) || in_radius(bvh, left + 1, point, limit)
}

fn distance_squared(vertices: [Vec3; 3], p: Vec3) -> f32 {
    let [a, b, c] = vertices;
    let n = (b - a).cross(c - a);
    let squared = n.norm_squared();
    let edges = [(a, b), (b, c), (c, a)];
    // The plane projection is interior iff it is on the interior side of every edge.
    if squared > 0.0
        && edges
            .iter()
            .all(|&(u, v)| (v - u).cross(p - u).dot(n) >= 0.0)
    {
        let height = (p - a).dot(n);
        return height * height / squared;
    }
    edges
        .into_iter()
        .map(|(u, v)| {
            let edge = v - u;
            let length = edge.norm_squared();
            let t = if length > 0.0 {
                ((p - u).dot(edge) / length).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (p - u - edge * t).norm_squared()
        })
        .fold(f32::INFINITY, f32::min)
}
