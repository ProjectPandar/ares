use super::super::super::mesh::Vec3;
use super::{Bounds, BvhTriangle};

#[derive(Clone, Copy)]
pub(super) struct Ray {
    pub(super) origin_f64: [f64; 3],
    pub(super) direction_f64: [f64; 3],
    pub(super) inverse_direction: [f64; 3],
    pub(super) neg_dir: [bool; 3],
    /// True when a zero or non-finite direction component can turn a slab
    /// product into NaN and requires the checked axis update.
    pub(super) has_zero_dir: bool,
}

impl Ray {
    #[inline]
    pub(super) fn new(origin: Vec3, direction: Vec3) -> Self {
        let origin_f64 = to_f64(origin);
        let direction_f64 = to_f64(direction);
        let inverse_direction = [
            direction_f64[0].recip(),
            direction_f64[1].recip(),
            direction_f64[2].recip(),
        ];
        Self {
            origin_f64,
            direction_f64,
            inverse_direction,
            neg_dir: [
                inverse_direction[0] < 0.0,
                inverse_direction[1] < 0.0,
                inverse_direction[2] < 0.0,
            ],
            has_zero_dir: direction_f64
                .iter()
                .any(|&component| component == 0.0 || !component.is_finite()),
        }
    }
}

#[inline]
pub(super) fn exact_near(bounds: Bounds, ray: &Ray, limit: f64) -> Option<f64> {
    let min_f = [
        f64::from(bounds.min.x),
        f64::from(bounds.min.y),
        f64::from(bounds.min.z),
    ];
    let max_f = [
        f64::from(bounds.max.x),
        f64::from(bounds.max.y),
        f64::from(bounds.max.z),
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

#[inline(always)]
fn conservative_axis(span: (f32, f32), ray: &Ray, axis: usize, interval: &mut (f64, f64)) {
    let (a, b) = if ray.neg_dir[axis] {
        (f64::from(span.1), f64::from(span.0))
    } else {
        (f64::from(span.0), f64::from(span.1))
    };
    let inverse = ray.inverse_direction[axis];
    let axis_near = (a - ray.origin_f64[axis]) * inverse;
    let axis_far = (b - ray.origin_f64[axis]) * inverse;
    if axis_near.is_nan() || axis_far.is_nan() {
        // A zero direction component on a box plane turns 0 * inf into NaN.
        // Treating the axis as unconstrained can only keep more nodes, so a
        // triangle whose own box test passes is never rejected here.
        return;
    }
    if axis_near > interval.0 {
        interval.0 = axis_near;
    }
    if axis_far < interval.1 {
        interval.1 = axis_far;
    }
}

#[inline(always)]
fn fast_axis<const AXIS: usize>(interval: &mut (f64, f64), span: (f32, f32), ray: &Ray) {
    let (a, b) = if ray.neg_dir[AXIS] {
        (f64::from(span.1), f64::from(span.0))
    } else {
        (f64::from(span.0), f64::from(span.1))
    };
    let inverse = ray.inverse_direction[AXIS];
    let axis_near = (a - ray.origin_f64[AXIS]) * inverse;
    let axis_far = (b - ray.origin_f64[AXIS]) * inverse;
    if axis_near > interval.0 {
        interval.0 = axis_near;
    }
    if axis_far < interval.1 {
        interval.1 = axis_far;
    }
}

#[inline]
pub(super) fn conservative_near(bounds: Bounds, ray: &Ray, limit: f64) -> Option<f64> {
    let (near, far) = if ray.has_zero_dir {
        let mut interval = (f64::NEG_INFINITY, f64::INFINITY);
        conservative_axis((bounds.min.x, bounds.max.x), ray, 0, &mut interval);
        conservative_axis((bounds.min.y, bounds.max.y), ray, 1, &mut interval);
        conservative_axis((bounds.min.z, bounds.max.z), ray, 2, &mut interval);
        interval
    } else {
        let mut interval = (f64::NEG_INFINITY, f64::INFINITY);
        fast_axis::<0>(&mut interval, (bounds.min.x, bounds.max.x), ray);
        fast_axis::<1>(&mut interval, (bounds.min.y, bounds.max.y), ray);
        fast_axis::<2>(&mut interval, (bounds.min.z, bounds.max.z), ray);
        interval
    };
    // Each slab endpoint rounds a subtraction of exact f32 coordinates followed
    // by multiplication by the reciprocal shared with the per-triangle test. Each
    // operation is within one f64 ulp, so the node's endpoint and max/min choice
    // can differ from a contained triangle's by a few ulps of that magnitude.
    // 64 f64::EPSILON dominates both that rounding and the endpoint selection.
    let abs_near = near.abs();
    let abs_far = far.abs();
    let scale = if abs_near > abs_far {
        abs_near
    } else {
        abs_far
    };
    let margin = 64.0 * f64::EPSILON * scale;
    let lower = near - margin;
    let upper = far + margin;
    (lower < limit && upper > 0.0 && lower <= upper).then_some(lower)
}

#[inline]
pub(super) fn triangle_hit_distance(triangle: &BvhTriangle, ray: &Ray) -> Option<f32> {
    let a = to_f64(triangle.vertices[0]);
    let edge_one = sub(to_f64(triangle.vertices[1]), a);
    let edge_two = sub(to_f64(triangle.vertices[2]), a);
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
