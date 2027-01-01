//! AABBTreeIndirect.hpp: serial Tree over target faces for `remap_painting`.

pub(crate) type Vector = [f32; 3];

pub(crate) const UNUSED: usize = usize::MAX;
pub(crate) const INNER: usize = usize::MAX - 1;
pub(crate) type Aabb = [Vector; 2];

#[derive(Clone, Copy)]
pub(crate) struct Node {
    index: usize,
    bounds: Aabb,
}

#[derive(Clone, Copy)]
struct Input {
    index: usize,
    bounds: Aabb,
    centroid: Vector,
}

fn triangle_bounds(a: Vector, b: Vector, c: Vector) -> Aabb {
    [
        std::array::from_fn(|axis| a[axis].min(b[axis]).min(c[axis])),
        std::array::from_fn(|axis| a[axis].max(b[axis]).max(c[axis])),
    ]
}

pub(crate) fn build_tree(vertices: &[Vector], faces: &[[u32; 3]]) -> Vec<Node> {
    let mut input = faces
        .iter()
        .enumerate()
        .map(|(index, face)| {
            let [a, b, c] = face.map(|vertex| vertices[vertex as usize]);
            Input {
                index,
                bounds: triangle_bounds(a, b, c),
                centroid: std::array::from_fn(|axis| {
                    (a[axis] + b[axis] + c[axis]) * (1.0_f32 / 3.0)
                }),
            }
        })
        .collect::<Vec<_>>();
    if input.is_empty() {
        return Vec::new();
    }
    let mut nodes = vec![
        Node {
            index: UNUSED,
            bounds: [[0.0; 3]; 2],
        };
        input.len().next_power_of_two() * 2 - 1
    ];
    let last = input.len() - 1;
    build_recursive(&mut input, &mut nodes, 0, 0, last);
    nodes
}

fn build_recursive(
    input: &mut [Input],
    nodes: &mut [Node],
    node: usize,
    left: usize,
    right: usize,
) {
    if left == right {
        nodes[node] = Node {
            index: input[left].index,
            bounds: input[left].bounds,
        };
        return;
    }
    let mut bounds = input[left].bounds;
    for entry in &input[left + 1..=right] {
        let [minimum, maximum] = &mut bounds;
        for (axis, (minimum, maximum)) in minimum.iter_mut().zip(maximum).enumerate() {
            *minimum = minimum.min(entry.bounds[0][axis]);
            *maximum = maximum.max(entry.bounds[1][axis]);
        }
    }
    let mut dimension = 0;
    for axis in 1..3 {
        if bounds[1][axis] - bounds[0][axis] > bounds[1][dimension] - bounds[0][dimension] {
            dimension = axis;
        }
    }
    let center = (left + right) / 2;
    partition(input, dimension, left, right, center);
    nodes[node] = Node {
        index: INNER,
        bounds,
    };
    build_recursive(input, nodes, node * 2 + 1, left, center);
    build_recursive(input, nodes, node * 2 + 2, center + 1, right);
}

fn partition(input: &mut [Input], dimension: usize, mut left: usize, mut right: usize, k: usize) {
    while left < right {
        let center = (left + right) / 2;
        let mut left_value = input[left].centroid[dimension];
        let mut center_value = input[center].centroid[dimension];
        let mut right_value = input[right].centroid[dimension];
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
        let mut i = left;
        let mut j = right - 1;
        input.swap(center, j);
        loop {
            i += 1;
            while input[i].centroid[dimension] < pivot {
                i += 1;
            }
            j -= 1;
            while input[j].centroid[dimension] > pivot && i < j {
                j -= 1;
            }
            if i >= j {
                break;
            }
            input.swap(i, j);
        }
        input.swap(i, right - 1);
        if k < i {
            right = i - 1;
        } else if k == i {
            break;
        } else {
            left = i + 1;
        }
    }
}

pub(crate) fn triangle_bounds_for(a: Vector, b: Vector, c: Vector) -> Aabb {
    triangle_bounds(a, b, c)
}

fn intersects(a: &Aabb, b: &Aabb) -> bool {
    (0..3).all(|axis| a[0][axis] <= b[1][axis] && b[0][axis] <= a[1][axis])
}

pub(crate) fn traverse(nodes: &[Node], query: &Aabb, mut callback: impl FnMut(usize)) {
    if !nodes.is_empty() {
        traverse_recursive(nodes, 0, query, &mut callback);
    }
}

fn traverse_recursive(
    nodes: &[Node],
    index: usize,
    query: &Aabb,
    callback: &mut impl FnMut(usize),
) {
    let node = nodes[index];
    if node.index == UNUSED || !intersects(query, &node.bounds) {
        return;
    }
    if node.index == INNER {
        traverse_recursive(nodes, index * 2 + 1, query, callback);
        traverse_recursive(nodes, index * 2 + 2, query, callback);
    } else {
        callback(node.index);
    }
}

fn point_triangle_distance_sq64(p: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    let sub = |u: [f64; 3], v: [f64; 3]| [u[0] - v[0], u[1] - v[1], u[2] - v[2]];
    let dot = |u: [f64; 3], v: [f64; 3]| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
    let closest_distance = |closest: [f64; 3]| {
        let d = sub(p, closest);
        dot(d, d)
    };
    let ab = sub(b, a);
    let ac = sub(c, a);
    let ap = sub(p, a);
    let d1 = dot(ab, ap);
    let d2 = dot(ac, ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return closest_distance(a);
    }
    let bp = sub(p, b);
    let d3 = dot(ab, bp);
    let d4 = dot(ac, bp);
    if d3 >= 0.0 && d4 <= d3 {
        return closest_distance(b);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return closest_distance([a[0] + v * ab[0], a[1] + v * ab[1], a[2] + v * ab[2]]);
    }
    let cp = sub(p, c);
    let d5 = dot(ab, cp);
    let d6 = dot(ac, cp);
    if d6 >= 0.0 && d5 <= d6 {
        return closest_distance(c);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return closest_distance([a[0] + w * ac[0], a[1] + w * ac[1], a[2] + w * ac[2]]);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        let bc = sub(c, b);
        return closest_distance([b[0] + w * bc[0], b[1] + w * bc[1], b[2] + w * bc[2]]);
    }
    let denom = 1.0 / (va + vb + vc);
    let v = vb * denom;
    let w = vc * denom;
    closest_distance([
        a[0] + ab[0] * v + ac[0] * w,
        a[1] + ab[1] * v + ac[1] * w,
        a[2] + ab[2] * v + ac[2] * w,
    ])
}

pub(super) fn squared_exterior_distance_f32(bounds: &Aabb, point: [f32; 3]) -> f32 {
    let mut distance = 0.0f32;
    for axis in 0..3 {
        let minimum = bounds[0][axis];
        let maximum = bounds[1][axis];
        let delta = if point[axis] < minimum {
            minimum - point[axis]
        } else if point[axis] > maximum {
            point[axis] - maximum
        } else {
            0.0
        };
        distance += delta * delta;
    }
    distance
}

pub(super) fn contains(bounds: &Aabb, point: [f32; 3]) -> bool {
    (0..3).all(|axis| bounds[0][axis] <= point[axis] && point[axis] <= bounds[1][axis])
}

fn squared_exterior_distance(bounds: &Aabb, point: [f64; 3]) -> f64 {
    (0..3)
        .map(|axis| {
            let minimum = f64::from(bounds[0][axis]);
            let maximum = f64::from(bounds[1][axis]);
            if point[axis] < minimum {
                (minimum - point[axis]).powi(2)
            } else if point[axis] > maximum {
                (point[axis] - maximum).powi(2)
            } else {
                0.0
            }
        })
        .sum()
}

struct Closest<'a> {
    nodes: &'a [Node],
    vertices: &'a [Vector],
    faces: &'a [[u32; 3]],
    point: [f64; 3],
    point_f32: [f32; 3],
}

impl Closest<'_> {
    fn visit_child(&self, child: usize, (best_dist, best_index): (f64, usize)) -> (f64, usize) {
        let (distance, candidate) = self.visit(child, best_dist, best_index);
        if distance < best_dist {
            (distance, candidate)
        } else {
            (best_dist, best_index)
        }
    }

    fn visit(&self, index: usize, best_dist: f64, best_index: usize) -> (f64, usize) {
        let node = self.nodes[index];
        if node.index != INNER {
            let [a, b, c] = self.faces[node.index].map(|vertex| {
                let v = self.vertices[vertex as usize];
                [f64::from(v[0]), f64::from(v[1]), f64::from(v[2])]
            });
            let distance = point_triangle_distance_sq64(self.point, a, b, c);
            return if distance < best_dist {
                (distance, node.index)
            } else {
                (best_dist, best_index)
            };
        }
        let left = index * 2 + 1;
        let right = left + 1;
        let mut best = (best_dist, best_index);
        let looked_left = contains(&self.nodes[left].bounds, self.point_f32);
        let looked_right = contains(&self.nodes[right].bounds, self.point_f32);
        if looked_left {
            best = self.visit_child(left, best);
        }
        if looked_right {
            best = self.visit_child(right, best);
        }
        let left_distance = squared_exterior_distance(&self.nodes[left].bounds, self.point);
        let right_distance = squared_exterior_distance(&self.nodes[right].bounds, self.point);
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

/// `AABBTreeIndirect::squared_distance_to_indexed_triangle_set` (`AABBTreeIndirect.hpp:557-635`):
/// float tree bounds and vertices, double closest-point test, left-first depth-first order and
/// strict `<` improvement (a tie keeps the first facet reached).
pub(crate) fn closest_facet(vertices: &[Vector], faces: &[[u32; 3]], point: [f32; 3]) -> usize {
    let nodes = build_tree(vertices, faces);
    if nodes.is_empty() {
        return 0;
    }
    let point64 = point.map(f64::from);
    Closest {
        nodes: &nodes,
        vertices,
        faces,
        point: point64,
        point_f32: point,
    }
    .visit(0, f64::INFINITY, 0)
    .1
}

mod closest_f32;
pub(crate) use closest_f32::{closest_facet_f32, within_distance_f32};

fn ray_hits_triangle(
    origin: [f64; 3],
    direction: [f64; 3],
    a: [f64; 3],
    b: [f64; 3],
    c: [f64; 3],
) -> bool {
    let sub = |u: [f64; 3], v: [f64; 3]| [u[0] - v[0], u[1] - v[1], u[2] - v[2]];
    let dot = |u: [f64; 3], v: [f64; 3]| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
    let cross = |u: [f64; 3], v: [f64; 3]| {
        [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ]
    };
    let e1 = sub(b, a);
    let e2 = sub(c, a);
    let pvec = cross(direction, e2);
    let det = dot(e1, pvec);
    if det.abs() < 1e-14 {
        return false;
    }
    let inv = 1.0 / det;
    let tvec = sub(origin, a);
    let u = dot(tvec, pvec) * inv;
    if !(0.0..=1.0).contains(&u) {
        return false;
    }
    let qvec = cross(tvec, e1);
    let v = dot(direction, qvec) * inv;
    if v < 0.0 || u + v > 1.0 {
        return false;
    }
    let t = dot(e2, qvec) * inv;
    t > 1e-9
}

fn ray_intersects_bounds(origin: [f64; 3], direction: [f64; 3], bounds: &Aabb) -> bool {
    let mut tmin = 0.0f64;
    let mut tmax = f64::INFINITY;
    for axis in 0..3 {
        let minimum = f64::from(bounds[0][axis]);
        let maximum = f64::from(bounds[1][axis]);
        let d = direction[axis];
        if d.abs() < 1e-15 {
            if origin[axis] < minimum || origin[axis] > maximum {
                return false;
            }
            continue;
        }
        let inv = 1.0 / d;
        let mut t1 = (minimum - origin[axis]) * inv;
        let mut t2 = (maximum - origin[axis]) * inv;
        if t1 > t2 {
            std::mem::swap(&mut t1, &mut t2);
        }
        tmin = tmin.max(t1);
        tmax = tmax.min(t2);
        if tmin > tmax {
            return false;
        }
    }
    tmax >= 0.0
}

/// `AABBMesh::query_ray_hits` any-hit test over the existing tree (`MeshUtils.cpp:506-551`).
pub(crate) fn any_ray_hit(
    vertices: &[Vector],
    indices: &[[u32; 3]],
    nodes: &[Node],
    origin: [f64; 3],
    direction: [f64; 3],
) -> bool {
    if nodes.is_empty() {
        return false;
    }
    let mut stack = vec![0usize];
    while let Some(index) = stack.pop() {
        let node = nodes[index];
        if node.index == UNUSED || !ray_intersects_bounds(origin, direction, &node.bounds) {
            continue;
        }
        if node.index == INNER {
            stack.push(index * 2 + 1);
            stack.push(index * 2 + 2);
        } else if node.index < indices.len() {
            let [a, b, c] = indices[node.index].map(|vertex| {
                let p = vertices[vertex as usize];
                [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])]
            });
            if ray_hits_triangle(origin, direction, a, b, c) {
                return true;
            }
        }
    }
    false
}
