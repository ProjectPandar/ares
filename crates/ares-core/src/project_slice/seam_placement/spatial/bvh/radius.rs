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
    // `AABBTreeIndirect.hpp:480-526` Ericson closest point on triangle.
    let ab = b - a;
    let ac = c - a;
    let ap = p - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return (p - a).norm_squared();
    }
    let bp = p - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 {
        return (p - b).norm_squared();
    }
    let vc = d1 * d4 - d3 * d2;
    if a != b && vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        let q = a + ab * v;
        return (p - q).norm_squared();
    }
    let cp = p - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        return (p - c).norm_squared();
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        let q = a + ac * w;
        return (p - q).norm_squared();
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        let q = b + (c - b) * w;
        return (p - q).norm_squared();
    }
    let denom = 1.0 / (va + vb + vc);
    let v = vb * denom;
    let w = vc * denom;
    let q = a + ab * v + ac * w;
    (p - q).norm_squared()
}
