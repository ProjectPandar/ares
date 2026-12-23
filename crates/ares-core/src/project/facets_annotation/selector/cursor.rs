//! TriangleSelector.cpp::TriangleCursor (:2369-2494), Barycentric (:220-244),
//! and segments_intersect_proj (:3020-3037).

use super::{Selector, Triangle, Vector, cross, dot, normalized, scale, squared_norm, sub};

/// `TriangleCursor::tolerance`.
pub(super) const TOLERANCE: f32 = 0.01;
/// `facet_angle_limit = cos(Geometry::deg2rad(5.0))`.
const FACET_ANGLE_LIMIT: f64 = 0.9961946980917455;

fn add(a: Vector, b: Vector) -> Vector {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn signed_volume_sign(a: Vector, b: Vector, c: Vector, d: Vector) -> bool {
    dot(cross(sub(b, a), sub(c, a)), sub(d, a)) > 0.0
}

struct Barycentric {
    a: Vector,
    x1: Vector,
    x2: Vector,
}

impl Barycentric {
    fn new(a: Vector, b: Vector, c: Vector) -> Self {
        let v0 = sub(b, a);
        let v1 = sub(c, a);
        let (d00, d01, d11) = (dot(v0, v0), dot(v0, v1), dot(v1, v1));
        let inv_denom = 1.0 / (d00 * d11 - d01 * d01);
        Self {
            a,
            x1: scale(sub(scale(v0, d11), scale(v1, d01)), inv_denom),
            x2: scale(sub(scale(v1, d00), scale(v0, d01)), inv_denom),
        }
    }

    fn calc(&self, point: Vector) -> Vector {
        let v2 = sub(point, self.a);
        let v = dot(v2, self.x1);
        let w = dot(v2, self.x2);
        [1.0 - v - w, v, w]
    }

    fn inside(&self, point: Vector) -> bool {
        self.calc(point)
            .iter()
            .all(|&coordinate| (0.0..=1.0).contains(&coordinate))
    }
}

pub(super) fn segments_intersect_proj(
    p1: Vector,
    p2: Vector,
    p3: Vector,
    p4: Vector,
    projection: (usize, usize),
) -> bool {
    let (u_axis, v_axis) = projection;
    let cross2d = |a: f32, b: f32, c: f32, d: f32| a * d - b * c;
    let (u1, v1) = (p1[u_axis], p1[v_axis]);
    let (u2, v2) = (p2[u_axis], p2[v_axis]);
    let (u3, v3) = (p3[u_axis], p3[v_axis]);
    let (u4, v4) = (p4[u_axis], p4[v_axis]);
    let (ru, rv) = (u2 - u1, v2 - v1);
    let (su, sv) = (u4 - u3, v4 - v3);
    let denom = cross2d(ru, rv, su, sv);
    if denom.abs() < 1e-10_f32 {
        return false;
    }
    let (dpu, dpv) = (u3 - u1, v3 - v1);
    let t1 = cross2d(dpu, dpv, su, sv) / denom;
    let t2 = cross2d(dpu, dpv, ru, rv) / denom;
    (0.0..=1.0).contains(&t1) && (0.0..=1.0).contains(&t2)
}

fn point_to_line_dist(point: Vector, a: Vector, b: Vector) -> f32 {
    let direction = normalized(sub(b, a));
    let diff = sub(point, a);
    let perpendicular = sub(diff, scale(direction, dot(direction, diff)));
    // `ParametrizedLine.h:81-90` uses `squaredNorm()` here.
    squared_norm(perpendicular).sqrt()
}

pub(super) struct TriangleCursor {
    center: Vector,
    dir: Vector,
    pub(super) radius_sqr: f32,
    barycentric: Barycentric,
}

impl TriangleCursor {
    pub(super) fn build(source: &Selector, triangle: Triangle) -> Self {
        let [pv0, pv1, pv2] = triangle
            .vertices
            .map(|index| source.vertices[index as usize]);
        let center = [
            (pv0[0] + pv1[0] + pv2[0]) / 3.0,
            (pv0[1] + pv1[1] + pv2[1]) / 3.0,
            (pv0[2] + pv1[2] + pv2[2]) / 3.0,
        ];
        let norm = source.face_normals[triangle.source_triangle];
        let radius = point_to_line_dist(center, pv0, pv1)
            .min(point_to_line_dist(center, pv0, pv2))
            .min(point_to_line_dist(center, pv1, pv2))
            .max(0.1);
        Self {
            center,
            dir: normalized(sub(center, add(center, norm))),
            radius_sqr: radius * radius,
            barycentric: Barycentric::new(pv0, pv1, pv2),
        }
    }

    pub(super) fn vertices_inside(&self, vertices: &[[f32; 3]], triangle: Triangle) -> usize {
        triangle
            .vertices
            .iter()
            .filter(|&&index| self.barycentric.inside(vertices[index as usize]))
            .count()
    }

    pub(super) fn is_pointer_in_triangle(&self, vertices: &[[f32; 3]], triangle: Triangle) -> bool {
        let [p1, p2, p3] = triangle.vertices.map(|index| vertices[index as usize]);
        let q1 = add(self.center, self.dir);
        let q2 = sub(self.center, self.dir);
        if signed_volume_sign(q1, p1, p2, p3) == signed_volume_sign(q2, p1, p2, p3) {
            return false;
        }
        let positive = signed_volume_sign(q1, q2, p1, p2);
        signed_volume_sign(q1, q2, p2, p3) == positive
            && signed_volume_sign(q1, q2, p3, p1) == positive
    }

    pub(super) fn is_edge_inside_cursor(&self, vertices: &[[f32; 3]], triangle: Triangle) -> bool {
        let mut projected = [[0.0; 3]; 3];
        let mut distances = [0.0; 3];
        for (slot, index) in triangle.vertices.into_iter().enumerate() {
            let point = vertices[index as usize];
            let diff = sub(point, self.center);
            distances[slot] = dot(diff, self.dir);
            projected[slot] = sub(point, scale(self.dir, distances[slot]));
        }
        for side in 0..3 {
            let (a, b) = (side, if side < 2 { side + 1 } else { 0 });
            let (dist_a, dist_b) = (distances[a], distances[b]);
            if (dist_a > TOLERANCE && dist_b > TOLERANCE)
                || (dist_a < -TOLERANCE && dist_b < -TOLERANCE)
            {
                continue;
            }
            let mut pt_a = projected[a];
            let mut pt_b = projected[b];
            if dist_a.abs() > TOLERANCE {
                let t = (TOLERANCE - dist_b) / (dist_a - dist_b);
                pt_a = add(scale(sub(projected[a], projected[b]), t), projected[b]);
            }
            if dist_b.abs() > TOLERANCE {
                let t = (TOLERANCE - dist_a) / (dist_b - dist_a);
                pt_b = add(scale(sub(projected[b], projected[a]), t), projected[a]);
            }
            if self.barycentric.inside(pt_a) || self.barycentric.inside(pt_b) {
                return true;
            }
            let uvw_a = self.barycentric.calc(pt_a);
            let uvw_b = self.barycentric.calc(pt_b);
            let uvw_0 = [1.0, 0.0, 0.0];
            let uvw_1 = [0.0, 1.0, 0.0];
            let uvw_2 = [0.0, 0.0, 1.0];
            if segments_intersect_proj(uvw_a, uvw_b, uvw_0, uvw_1, (0, 1))
                || segments_intersect_proj(uvw_a, uvw_b, uvw_0, uvw_2, (0, 1))
                || segments_intersect_proj(uvw_a, uvw_b, uvw_1, uvw_2, (0, 1))
            {
                return true;
            }
        }
        false
    }

    pub(super) fn is_facet_visible(&self, normals: &[Vector], facet: usize) -> bool {
        check_normal(normals[facet], self.dir)
    }
}

pub(super) fn check_normal(facet_normal: Vector, camera_dir: Vector) -> bool {
    let a = -dot(facet_normal, camera_dir);
    let clamped = a.clamp(0.0, 1.0);
    f64::from(clamped) >= FACET_ANGLE_LIMIT
}
