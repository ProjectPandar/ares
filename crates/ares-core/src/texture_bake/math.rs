//! Eigen `Vec3f`/`Vec3d` fixed-vector operation order used by TextureBake.

pub(super) type Vec3f = [f32; 3];
pub(super) type Vec3d = [f64; 3];

#[inline]
pub(super) fn add_f(a: Vec3f, b: Vec3f) -> Vec3f {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
pub(super) fn scale_f(a: Vec3f, s: f32) -> Vec3f {
    [a[0] * s, a[1] * s, a[2] * s]
}

#[inline]
pub(super) fn dot_f(a: Vec3f, b: Vec3f) -> f32 {
    (a[0] * b[0] + a[1] * b[1]) + a[2] * b[2]
}

#[inline]
pub(super) fn sub_f(a: Vec3f, b: Vec3f) -> Vec3f {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
pub(super) fn cross_f(a: Vec3f, b: Vec3f) -> Vec3f {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
pub(super) fn squared_norm_f(v: Vec3f) -> f32 {
    v[0] * v[0] + (v[1] * v[1] + v[2] * v[2])
}

#[inline]
pub(super) fn norm_f(v: Vec3f) -> f32 {
    squared_norm_f(v).sqrt()
}

#[inline]
pub(super) fn normalize_f(v: Vec3f) -> Vec3f {
    let z = squared_norm_f(v);
    if z > 0.0 {
        let d = z.sqrt();
        [v[0] / d, v[1] / d, v[2] / d]
    } else {
        v
    }
}

#[inline]
pub(super) fn cast_d(v: Vec3f) -> Vec3d {
    [f64::from(v[0]), f64::from(v[1]), f64::from(v[2])]
}

#[inline]
pub(super) fn cast_f(v: Vec3d) -> Vec3f {
    [v[0] as f32, v[1] as f32, v[2] as f32]
}

#[inline]
pub(super) fn add_d(a: Vec3d, b: Vec3d) -> Vec3d {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
pub(super) fn sub_d(a: Vec3d, b: Vec3d) -> Vec3d {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
pub(super) fn scale_d(a: Vec3d, s: f64) -> Vec3d {
    [a[0] * s, a[1] * s, a[2] * s]
}

#[inline]
pub(super) fn add_assign_d(a: &mut Vec3d, b: Vec3d) {
    a[0] += b[0];
    a[1] += b[1];
    a[2] += b[2];
}

#[inline]
pub(super) fn dot_d(a: Vec3d, b: Vec3d) -> f64 {
    (a[0] * b[0] + a[1] * b[1]) + a[2] * b[2]
}

#[inline]
pub(super) fn cross_d(a: Vec3d, b: Vec3d) -> Vec3d {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
pub(super) fn squared_norm_d(v: Vec3d) -> f64 {
    (v[0] * v[0] + v[1] * v[1]) + v[2] * v[2]
}

#[inline]
pub(super) fn norm_d(v: Vec3d) -> f64 {
    squared_norm_d(v).sqrt()
}

#[inline]
pub(super) fn normalize_d(v: Vec3d) -> Vec3d {
    let z = squared_norm_d(v);
    if z > 0.0 {
        let d = z.sqrt();
        [v[0] / d, v[1] / d, v[2] / d]
    } else {
        [0.0, 0.0, 1.0]
    }
}
