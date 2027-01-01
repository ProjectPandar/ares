//! `AABBTreeIndirect.hpp:480-668, 801-860`: the float-scalar closest-point and
//! in-radius queries used by `TextureDisplacement.cpp` with `Vec3f`.

use super::{INNER, Node, Vector, contains, squared_exterior_distance_f32};

#[inline]
fn sub(a: Vector, b: Vector) -> Vector {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn dot(a: Vector, b: Vector) -> f32 {
    (a[0] * b[0] + a[1] * b[1]) + a[2] * b[2]
}

#[inline]
fn squared_norm(v: Vector) -> f32 {
    v[0] * v[0] + (v[1] * v[1] + v[2] * v[2])
}

fn closest_point_to_triangle(p: Vector, a: Vector, b: Vector, c: Vector) -> (Vector, f32) {
    let finish = |closest: Vector| {
        let distance = sub(p, closest);
        (closest, squared_norm(distance))
    };
    let ab = sub(b, a);
    let ac = sub(c, a);
    let ap = sub(p, a);
    let d1 = dot(ab, ap);
    let d2 = dot(ac, ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return finish(a);
    }
    let bp = sub(p, b);
    let d3 = dot(ab, bp);
    let d4 = dot(ac, bp);
    if d3 >= 0.0 && d4 <= d3 {
        return finish(b);
    }
    let vc = d1 * d4 - d3 * d2;
    if a != b && vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return finish([a[0] + v * ab[0], a[1] + v * ab[1], a[2] + v * ab[2]]);
    }
    let cp = sub(p, c);
    let d5 = dot(ab, cp);
    let d6 = dot(ac, cp);
    if d6 >= 0.0 && d5 <= d6 {
        return finish(c);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return finish([a[0] + w * ac[0], a[1] + w * ac[1], a[2] + w * ac[2]]);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        let bc = sub(c, b);
        return finish([b[0] + w * bc[0], b[1] + w * bc[1], b[2] + w * bc[2]]);
    }
    let denom = 1.0 / (va + vb + vc);
    let v = vb * denom;
    let w = vc * denom;
    finish([
        a[0] + ab[0] * v + ac[0] * w,
        a[1] + ab[1] * v + ac[1] * w,
        a[2] + ab[2] * v + ac[2] * w,
    ])
}

struct ClosestF32<'a> {
    nodes: &'a [Node],
    vertices: &'a [Vector],
    faces: &'a [[u32; 3]],
    point: Vector,
}

impl ClosestF32<'_> {
    fn visit_child(&self, child: usize, best: (f32, usize, Vector)) -> (f32, usize, Vector) {
        let candidate = self.visit(child, best);
        if candidate.0 < best.0 {
            candidate
        } else {
            best
        }
    }

    fn visit(&self, index: usize, best: (f32, usize, Vector)) -> (f32, usize, Vector) {
        let node = self.nodes[index];
        if node.index != INNER {
            let [a, b, c] = self.faces[node.index].map(|vertex| self.vertices[vertex as usize]);
            let (foot, distance) = closest_point_to_triangle(self.point, a, b, c);
            return if distance < best.0 {
                (distance, node.index, foot)
            } else {
                best
            };
        }
        let left = index * 2 + 1;
        let right = left + 1;
        let mut best = best;
        let looked_left = contains(&self.nodes[left].bounds, self.point);
        let looked_right = contains(&self.nodes[right].bounds, self.point);
        if looked_left {
            best = self.visit_child(left, best);
        }
        if looked_right {
            best = self.visit_child(right, best);
        }
        let left_distance = squared_exterior_distance_f32(&self.nodes[left].bounds, self.point);
        let right_distance = squared_exterior_distance_f32(&self.nodes[right].bounds, self.point);
        let mut order = [
            (left, left_distance, looked_left),
            (right, right_distance, looked_right),
        ];
        if left_distance >= right_distance {
            order.swap(0, 1);
        }
        for (child, distance, looked) in order {
            if !looked && distance < best.0 {
                best = self.visit_child(child, best);
            }
        }
        best
    }
}

/// `squared_distance_to_indexed_triangle_set` with `VectorType = Vec3f`:
/// float closest point, squared distance and foot point. Ties keep the first
/// facet reached; an empty tree returns `(-1, 0, [0; 3])`.
pub(crate) fn closest_facet_f32(
    vertices: &[Vector],
    faces: &[[u32; 3]],
    nodes: &[Node],
    point: Vector,
    foot_out: &mut Vector,
) -> (f32, usize) {
    if nodes.is_empty() {
        *foot_out = [0.0; 3];
        return (-1.0, 0);
    }
    let (distance, index, foot) = ClosestF32 {
        nodes,
        vertices,
        faces,
        point,
    }
    .visit(0, (f32::INFINITY, 0, [0.0; 3]));
    *foot_out = foot;
    (distance, index)
}

/// `is_any_triangle_in_radius` (`AABBTreeIndirect.hpp:827-856`) with `Vec3f`.
pub(crate) fn any_triangle_in_radius_f32(
    vertices: &[Vector],
    faces: &[[u32; 3]],
    nodes: &[Node],
    point: Vector,
    radius_sq: f32,
) -> bool {
    if nodes.is_empty() {
        return false;
    }
    let mut stack = [0usize; 64];
    let mut len = 1usize;
    while len > 0 {
        len -= 1;
        let index = stack[len];
        let node = nodes[index];
        if node.index != INNER {
            let [a, b, c] = faces[node.index].map(|vertex| vertices[vertex as usize]);
            let (_, distance) = closest_point_to_triangle(point, a, b, c);
            if distance < radius_sq {
                return true;
            }
            continue;
        }
        let left = index * 2 + 1;
        let right = left + 1;
        let left_distance = squared_exterior_distance_f32(&nodes[left].bounds, point);
        let right_distance = squared_exterior_distance_f32(&nodes[right].bounds, point);
        let left_inside = contains(&nodes[left].bounds, point);
        let right_inside = contains(&nodes[right].bounds, point);
        let (first, first_distance, second, second_distance) = if left_inside != right_inside {
            if left_inside {
                (left, left_distance, right, right_distance)
            } else {
                (right, right_distance, left, left_distance)
            }
        } else if left_distance <= right_distance {
            (left, left_distance, right, right_distance)
        } else {
            (right, right_distance, left, left_distance)
        };
        if second_distance < radius_sq {
            stack[len] = second;
            len += 1;
        }
        if first_distance < radius_sq {
            stack[len] = first;
            len += 1;
        }
    }
    false
}

/// Whether the squared distance from `point` to the triangle set is below `limit_sq`; same
/// closest-point math as `closest_facet_f32`, stopping at the first triangle within the limit.
pub(crate) fn within_distance_f32(
    vertices: &[Vector],
    faces: &[[u32; 3]],
    nodes: &[Node],
    point: Vector,
    limit_sq: f32,
) -> bool {
    if nodes.is_empty() {
        return true;
    }
    let mut stack = [0usize; 64];
    let mut len = 1usize;
    while len > 0 {
        len -= 1;
        let index = stack[len];
        let node = nodes[index];
        if node.index != INNER {
            let [a, b, c] = faces[node.index].map(|vertex| vertices[vertex as usize]);
            let (_, distance) = closest_point_to_triangle(point, a, b, c);
            if distance < limit_sq {
                return true;
            }
            continue;
        }
        let left = index * 2 + 1;
        let right = left + 1;
        let left_distance = squared_exterior_distance_f32(&nodes[left].bounds, point);
        let right_distance = squared_exterior_distance_f32(&nodes[right].bounds, point);
        let left_inside = contains(&nodes[left].bounds, point);
        let right_inside = contains(&nodes[right].bounds, point);
        let (first, first_distance, second, second_distance) = if left_inside != right_inside {
            if left_inside {
                (left, left_distance, right, right_distance)
            } else {
                (right, right_distance, left, left_distance)
            }
        } else if left_distance <= right_distance {
            (left, left_distance, right, right_distance)
        } else {
            (right, right_distance, left, left_distance)
        };
        if second_distance < limit_sq {
            stack[len] = second;
            len += 1;
        }
        if first_distance < limit_sq {
            stack[len] = first;
            len += 1;
        }
    }
    false
}
