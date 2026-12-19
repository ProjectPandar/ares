use super::super::mesh::{TriangleMesh, Vec3};

mod build;
mod radius;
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

    fn intersects_ray(self, origin: Vec3, inverse_direction: [f64; 3], limit: f64) -> bool {
        let mut min = [
            f64::from(self.min.x),
            f64::from(self.min.y),
            f64::from(self.min.z),
        ];
        let mut max = [
            f64::from(self.max.x),
            f64::from(self.max.y),
            f64::from(self.max.z),
        ];
        let origin = [
            f64::from(origin.x),
            f64::from(origin.y),
            f64::from(origin.z),
        ];
        for axis in 0..3 {
            if inverse_direction[axis] < 0.0 {
                std::mem::swap(&mut min[axis], &mut max[axis]);
            }
        }
        let mut near = (min[0] - origin[0]) * inverse_direction[0];
        let mut far = (max[0] - origin[0]) * inverse_direction[0];
        let y_near = (min[1] - origin[1]) * inverse_direction[1];
        let y_far = (max[1] - origin[1]) * inverse_direction[1];
        if near > y_far || y_near > far {
            return false;
        }
        if y_near > near {
            near = y_near;
        }
        if y_far < far {
            far = y_far;
        }
        let z_near = (min[2] - origin[2]) * inverse_direction[2];
        if z_near > far {
            return false;
        }
        let z_far = (max[2] - origin[2]) * inverse_direction[2];
        if near > z_far {
            return false;
        }
        if z_near > near {
            near = z_near;
        }
        if z_far < far {
            far = z_far;
        }
        near < limit && far > 0.0
    }
}

#[derive(Clone, Copy)]
struct Node {
    bounds: Bounds,
    offset: usize,
    count: usize,
}

#[derive(Clone, Copy)]
struct BvhTriangle {
    vertices: [Vec3; 3],
    triangle: usize,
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
        let ray = Ray {
            origin,
            direction,
            inverse_direction: [
                f64::from(direction.x).recip(),
                f64::from(direction.y).recip(),
                f64::from(direction.z).recip(),
            ],
        };
        first_hit_recursive(&self.nodes, &self.triangles, 0, ray, f64::INFINITY)
            .map(|hit| hit.triangle)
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
        let ray = Ray {
            origin,
            direction,
            inverse_direction: [
                f64::from(direction.x).recip(),
                f64::from(direction.y).recip(),
                f64::from(direction.z).recip(),
            ],
        };
        all_hits_recursive(&self.nodes, &self.triangles, 0, ray, hits);
        hits.sort_unstable_by(|left, right| left.distance.total_cmp(&right.distance));
    }
}

#[derive(Clone, Copy)]
struct Ray {
    origin: Vec3,
    direction: Vec3,
    inverse_direction: [f64; 3],
}

#[derive(Clone, Copy)]
pub(in crate::project_slice::seam_placement) struct Hit {
    pub(in crate::project_slice::seam_placement) triangle: usize,
    distance: f32,
}

fn first_hit_recursive(
    nodes: &[Node],
    triangles: &[BvhTriangle],
    node_index: usize,
    ray: Ray,
    limit: f64,
) -> Option<Hit> {
    let node = nodes[node_index];
    if !node
        .bounds
        .intersects_ray(ray.origin, ray.inverse_direction, limit)
    {
        return None;
    }
    if node.count > 0 {
        let triangle = &triangles[node.offset];
        return triangle_hit(triangle, ray.origin, ray.direction)
            .filter(|hit| f64::from(hit.distance) < limit);
    }
    let left = first_hit_recursive(nodes, triangles, node_index + 1, ray, limit);
    let next_limit = left.map_or(limit, |hit| f64::from(hit.distance));
    let right = first_hit_recursive(nodes, triangles, node.offset, ray, next_limit);
    right.or(left)
}

fn all_hits_recursive(
    nodes: &[Node],
    triangles: &[BvhTriangle],
    node_index: usize,
    ray: Ray,
    hits: &mut Vec<Hit>,
) {
    let node = nodes[node_index];
    if !node
        .bounds
        .intersects_ray(ray.origin, ray.inverse_direction, f64::INFINITY)
    {
        return;
    }
    if node.count > 0 {
        let triangle = &triangles[node.offset];
        if let Some(hit) = triangle_hit(triangle, ray.origin, ray.direction) {
            hits.push(hit);
        }
        return;
    }
    all_hits_recursive(nodes, triangles, node_index + 1, ray, hits);
    all_hits_recursive(nodes, triangles, node.offset, ray, hits);
}

fn triangle_hit(triangle: &BvhTriangle, origin: Vec3, direction: Vec3) -> Option<Hit> {
    let a = to_f64(triangle.vertices[0]);
    let edge_one = sub(to_f64(triangle.vertices[1]), a);
    let edge_two = sub(to_f64(triangle.vertices[2]), a);
    let direction = to_f64(direction);
    let p = cross(direction, edge_two);
    let determinant = dot(edge_one, p);
    let offset = sub(to_f64(origin), a);
    let u = dot(offset, p);
    let q = cross(offset, edge_one);
    let v = dot(direction, q);
    if determinant > 0.000_001 {
        if u < 0.0 || u > determinant || v < 0.0 || u + v > determinant {
            return None;
        }
    } else if determinant < -0.000_001 {
        if u > 0.0 || u < determinant || v > 0.0 || u + v < determinant {
            return None;
        }
    } else {
        return None;
    }
    let distance = dot(edge_two, q) / determinant;
    (distance > 0.0).then_some(Hit {
        triangle: triangle.triangle,
        distance: distance as f32,
    })
}

fn to_f64(value: Vec3) -> [f64; 3] {
    [f64::from(value.x), f64::from(value.y), f64::from(value.z)]
}

fn sub(left: [f64; 3], right: [f64; 3]) -> [f64; 3] {
    [left[0] - right[0], left[1] - right[1], left[2] - right[2]]
}

fn dot(left: [f64; 3], right: [f64; 3]) -> f64 {
    left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
}

fn cross(left: [f64; 3], right: [f64; 3]) -> [f64; 3] {
    [
        left[1] * right[2] - left[2] * right[1],
        left[2] * right[0] - left[0] * right[2],
        left[0] * right[1] - left[1] * right[0],
    ]
}
