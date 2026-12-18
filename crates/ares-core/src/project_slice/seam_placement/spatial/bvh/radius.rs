use super::{TriangleBvh, TriangleMesh, Vec3};
use crate::project_slice::seam_placement::mesh::Triangle;

impl TriangleBvh {
    pub(in crate::project_slice::seam_placement) fn any_in_radius(
        &self,
        mesh: &TriangleMesh,
        point: Vec3,
        radius: f32,
    ) -> bool {
        !self.nodes.is_empty() && in_radius(self, mesh, 0, point, radius * radius)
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

fn intersects_box(bvh: &TriangleBvh, node_index: usize, low: Vec3, high: Vec3) -> bool {
    let node = bvh.nodes[node_index];
    let bounds = node.bounds;
    if bounds.min.x > high.x || bounds.max.x < low.x {
        return false;
    }
    if bounds.min.y > high.y || bounds.max.y < low.y {
        return false;
    }
    if bounds.min.z > high.z || bounds.max.z < low.z {
        return false;
    }
    if node.count > 0 {
        return true;
    }
    intersects_box(bvh, node_index + 1, low, high) || intersects_box(bvh, node.offset, low, high)
}

fn in_radius(
    bvh: &TriangleBvh,
    mesh: &TriangleMesh,
    node_index: usize,
    point: Vec3,
    limit: f32,
) -> bool {
    let node = bvh.nodes[node_index];
    let bounds = node.bounds;
    let offset = (bounds.min - point)
        .max(point - bounds.max)
        .max(Vec3::default());
    if offset.norm_squared() > limit {
        return false;
    }
    if node.count > 0 {
        let triangle = bvh.triangles[node.offset].triangle;
        return distance_squared(mesh.triangles[triangle], point) < limit;
    }
    in_radius(bvh, mesh, node_index + 1, point, limit)
        || in_radius(bvh, mesh, node.offset, point, limit)
}

fn distance_squared(triangle: Triangle, p: Vec3) -> f32 {
    let [a, b, c] = triangle.vertices;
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
