use crate::project_slice::seam_placement::mesh::{Triangle, Vec3};

fn ref_bounds(triangle: &Triangle) -> (Vec3, Vec3) {
    let vertices = triangle.vertices;
    (
        vertices[0].min(vertices[1]).min(vertices[2]),
        vertices[0].max(vertices[1]).max(vertices[2]),
    )
}

fn ref_span_bounds(
    triangles: &[Triangle],
    order: &[usize],
    left: usize,
    right: usize,
) -> (Vec3, Vec3) {
    let mut bounds = ref_bounds(&triangles[order[left]]);
    for &index in &order[left + 1..=right] {
        let (min, max) = ref_bounds(&triangles[index]);
        bounds = (bounds.0.min(min), bounds.1.max(max));
    }
    bounds
}

fn ref_split_dimension((min, max): (Vec3, Vec3)) -> usize {
    let extent = max - min;
    if extent.x >= extent.y && extent.x >= extent.z {
        0
    } else if extent.y >= extent.z {
        1
    } else {
        2
    }
}

fn ref_partition(
    order: &mut [usize],
    triangles: &[Triangle],
    dimension: usize,
    mut left: usize,
    mut right: usize,
    target: usize,
) {
    while left < right {
        let center = (left + right) / 2;
        let mut left_value = triangles[order[left]].centroid().axis(dimension);
        let mut center_value = triangles[order[center]].centroid().axis(dimension);
        let mut right_value = triangles[order[right]].centroid().axis(dimension);
        if left_value > center_value {
            order.swap(left, center);
            std::mem::swap(&mut left_value, &mut center_value);
        }
        if left_value > right_value {
            order.swap(left, right);
            right_value = left_value;
        }
        if center_value > right_value {
            order.swap(center, right);
            center_value = right_value;
        }
        let pivot = center_value;
        if right <= left + 2 {
            break;
        }
        let mut first = left;
        let mut last = right - 1;
        order.swap(center, last);
        loop {
            first += 1;
            while triangles[order[first]].centroid().axis(dimension) < pivot {
                first += 1;
            }
            last -= 1;
            while triangles[order[last]].centroid().axis(dimension) > pivot && first < last {
                last -= 1;
            }
            if first >= last {
                break;
            }
            order.swap(first, last);
        }
        order.swap(first, right - 1);
        match target.cmp(&first) {
            std::cmp::Ordering::Less => right = first - 1,
            std::cmp::Ordering::Equal => break,
            std::cmp::Ordering::Greater => left = first + 1,
        }
    }
}

pub(super) fn reference_rank_order(triangles: &[Triangle]) -> Vec<usize> {
    fn assign(
        order: &mut [usize],
        triangles: &[Triangle],
        left: usize,
        right: usize,
        ranked: &mut Vec<usize>,
    ) {
        if left == right {
            ranked.push(order[left]);
            return;
        }
        let dimension = ref_split_dimension(ref_span_bounds(triangles, order, left, right));
        let center = (left + right) / 2;
        ref_partition(order, triangles, dimension, left, right, center);
        assign(order, triangles, left, center, ranked);
        assign(order, triangles, center + 1, right, ranked);
    }

    let mut order = (0..triangles.len()).collect::<Vec<_>>();
    let mut ranked = Vec::with_capacity(triangles.len());
    if !order.is_empty() {
        let right = order.len() - 1;
        assign(&mut order, triangles, 0, right, &mut ranked);
    }
    ranked
}

fn ref_intersects_ray(
    (min, max): (Vec3, Vec3),
    origin: Vec3,
    inverse: [f64; 3],
    limit: f64,
) -> bool {
    let mut min = [f64::from(min.x), f64::from(min.y), f64::from(min.z)];
    let mut max = [f64::from(max.x), f64::from(max.y), f64::from(max.z)];
    let origin = [
        f64::from(origin.x),
        f64::from(origin.y),
        f64::from(origin.z),
    ];
    for axis in 0..3 {
        if inverse[axis] < 0.0 {
            std::mem::swap(&mut min[axis], &mut max[axis]);
        }
    }
    let mut near = (min[0] - origin[0]) * inverse[0];
    let mut far = (max[0] - origin[0]) * inverse[0];
    let y_near = (min[1] - origin[1]) * inverse[1];
    let y_far = (max[1] - origin[1]) * inverse[1];
    if near > y_far || y_near > far {
        return false;
    }
    if y_near > near {
        near = y_near;
    }
    if y_far < far {
        far = y_far;
    }
    let z_near = (min[2] - origin[2]) * inverse[2];
    if z_near > far {
        return false;
    }
    let z_far = (max[2] - origin[2]) * inverse[2];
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

fn vec3_to_f64(value: Vec3) -> [f64; 3] {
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

fn ref_triangle_hit(triangle: &Triangle, origin: Vec3, direction: Vec3) -> Option<f32> {
    let a = vec3_to_f64(triangle.vertices[0]);
    let edge_one = sub(vec3_to_f64(triangle.vertices[1]), a);
    let edge_two = sub(vec3_to_f64(triangle.vertices[2]), a);
    let direction = vec3_to_f64(direction);
    let p = cross(direction, edge_two);
    let determinant = dot(edge_one, p);
    let offset = sub(vec3_to_f64(origin), a);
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
    (distance > 0.0).then_some(distance as f32)
}

pub(super) fn ref_first_hit(
    triangles: &[Triangle],
    rank_order: &[usize],
    origin: Vec3,
    direction: Vec3,
) -> Option<usize> {
    let inverse = [
        f64::from(direction.x).recip(),
        f64::from(direction.y).recip(),
        f64::from(direction.z).recip(),
    ];
    let mut best: Option<(f32, usize)> = None;
    for &triangle in rank_order {
        let value = &triangles[triangle];
        if !ref_intersects_ray(ref_bounds(value), origin, inverse, f64::INFINITY) {
            continue;
        }
        if let Some(distance) = ref_triangle_hit(value, origin, direction)
            && f64::from(distance) < f64::INFINITY
            && best.map_or(true, |(best_distance, _)| distance < best_distance)
        {
            best = Some((distance, triangle));
        }
    }
    best.map(|(_, triangle)| triangle)
}

pub(super) fn ref_all_hits(
    triangles: &[Triangle],
    rank_order: &[usize],
    origin: Vec3,
    direction: Vec3,
) -> Vec<(usize, f32)> {
    let inverse = [
        f64::from(direction.x).recip(),
        f64::from(direction.y).recip(),
        f64::from(direction.z).recip(),
    ];
    let mut hits = Vec::new();
    for &triangle in rank_order {
        let value = &triangles[triangle];
        if !ref_intersects_ray(ref_bounds(value), origin, inverse, f64::INFINITY) {
            continue;
        }
        if let Some(distance) = ref_triangle_hit(value, origin, direction) {
            hits.push((triangle, distance));
        }
    }
    hits.sort_unstable_by(|left, right| left.1.total_cmp(&right.1));
    hits
}

fn ref_distance_squared(vertices: [Vec3; 3], p: Vec3) -> f32 {
    let [a, b, c] = vertices;
    let n = (b - a).cross(c - a);
    let squared = n.norm_squared();
    let edges = [(a, b), (b, c), (c, a)];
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

fn ref_box_offset_squared((min, max): (Vec3, Vec3), point: Vec3) -> f32 {
    (min - point)
        .max(point - max)
        .max(Vec3::default())
        .norm_squared()
}

pub(super) fn ref_any_in_radius(triangles: &[Triangle], point: Vec3, radius: f32) -> bool {
    let limit = radius * radius;
    triangles.iter().any(|triangle| {
        let bounds = ref_bounds(triangle);
        if ref_box_offset_squared(bounds, point) > limit {
            return false;
        }
        ref_distance_squared(triangle.vertices, point) < limit
    })
}

pub(super) fn ref_any_intersects_box(triangles: &[Triangle], low: Vec3, high: Vec3) -> bool {
    triangles.iter().any(|triangle| {
        let (min, max) = ref_bounds(triangle);
        !(min.x > high.x
            || max.x < low.x
            || min.y > high.y
            || max.y < low.y
            || min.z > high.z
            || max.z < low.z)
    })
}
