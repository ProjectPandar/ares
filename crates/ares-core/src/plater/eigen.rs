//! The Eigen 5.0.1 geometry `Geometry::rotation_transform`,
//! `translation_transform` and `Transformation::get_rotation_by_quaternion`
//! build on (`Geometry.cpp:335-359, 481-489`; Eigen is `deps/Eigen`,
//! 5.0.1), in the operation order of an x86-64 SSE2 build.

use crate::Transform3d;
use crate::scalar_math::{atan2_f64, cos_f64, sin_f64};

/// Eigen `Quaternion<double>`.
#[derive(Clone, Copy, Debug)]
struct Quaternion {
    x: f64,
    y: f64,
    z: f64,
    w: f64,
}

impl Quaternion {
    /// `QuaternionBase::operator=(const AngleAxis&)` (`Quaternion.h:617-624`).
    fn from_angle_axis(angle: f64, axis: [f64; 3]) -> Self {
        let half = 0.5 * angle;
        let sin = sin_f64(half);
        Self {
            x: sin * axis[0],
            y: sin * axis[1],
            z: sin * axis[2],
            w: cos_f64(half),
        }
    }

    /// `quat_product` for `double` with SSE2 (`arch/Geometry_SIMD.h:87-127`):
    /// two packets per operand and `paddsub`.
    fn mul(self, b: Self) -> Self {
        let a = self;
        Self {
            x: (a.w * b.x + a.y * b.z) - (a.z * b.y - a.x * b.w),
            y: (a.w * b.y + a.y * b.w) + (a.z * b.x - a.x * b.z),
            z: (a.w * b.z - a.y * b.x) + (a.z * b.w + a.x * b.y),
            w: (a.w * b.w - a.y * b.y) - (a.z * b.z + a.x * b.x),
        }
    }

    /// `QuaternionBase::toRotationMatrix` (`Quaternion.h:646-678`).
    fn to_rotation_matrix(self) -> [[f64; 3]; 3] {
        let tx = 2.0 * self.x;
        let ty = 2.0 * self.y;
        let tz = 2.0 * self.z;
        let twx = tx * self.w;
        let twy = ty * self.w;
        let twz = tz * self.w;
        let txx = tx * self.x;
        let txy = ty * self.x;
        let txz = tz * self.x;
        let tyy = ty * self.y;
        let tyz = tz * self.y;
        let tzz = tz * self.z;
        [
            [1.0 - (tyy + tzz), txy - twz, txz + twy],
            [txy + twz, 1.0 - (txx + tzz), tyz - twx],
            [txz - twy, tyz + twx, 1.0 - (txx + tyy)],
        ]
    }

    /// `quaternionbase_assign_impl<Other, 3, 3>` (`Quaternion.h:883-914`).
    fn from_rotation_matrix(m: [[f64; 3]; 3]) -> Self {
        let mut t = m[0][0] + m[1][1] + m[2][2];
        if t > 0.0 {
            t = (t + 1.0).sqrt();
            let w = 0.5 * t;
            t = 0.5 / t;
            return Self {
                x: (m[2][1] - m[1][2]) * t,
                y: (m[0][2] - m[2][0]) * t,
                z: (m[1][0] - m[0][1]) * t,
                w,
            };
        }
        let mut i = 0;
        if m[1][1] > m[0][0] {
            i = 1;
        }
        if m[2][2] > m[i][i] {
            i = 2;
        }
        let j = (i + 1) % 3;
        let k = (j + 1) % 3;
        t = (m[i][i] - m[j][j] - m[k][k] + 1.0).sqrt();
        let mut coeffs = [0.0; 3];
        coeffs[i] = 0.5 * t;
        t = 0.5 / t;
        let w = (m[k][j] - m[j][k]) * t;
        coeffs[j] = (m[j][i] + m[i][j]) * t;
        coeffs[k] = (m[k][i] + m[i][k]) * t;
        Self {
            x: coeffs[0],
            y: coeffs[1],
            z: coeffs[2],
            w,
        }
    }

    /// `coeffs().normalize()`: the SSE2 `squaredNorm` reduction pairs
    /// `(x, y)` with `(z, w)`.
    fn normalized(self) -> Self {
        let squared = (self.x * self.x + self.z * self.z) + (self.y * self.y + self.w * self.w);
        if squared <= 0.0 {
            return self;
        }
        let norm = squared.sqrt();
        Self {
            x: self.x / norm,
            y: self.y / norm,
            z: self.z / norm,
            w: self.w / norm,
        }
    }
}

/// `Transform3d::Identity()` with `linear() *= rotation` (`Transform::rotate`).
fn rotation_matrix_transform(rotation: [[f64; 3]; 3]) -> Transform3d {
    let identity = Transform3d::IDENTITY;
    let mut rows = [[0.0; 4]; 4];
    for (row, values) in rotation.iter().enumerate() {
        rows[row][..3].copy_from_slice(values);
    }
    rows[3][3] = 1.0;
    identity.then(Transform3d::from_rows(rows))
}

/// `Transform3d::rotate(const Eigen::AngleAxisd&)` (`Transform.h:899-903`):
/// `linear() *= Eigen::AngleAxis::toRotationMatrix()` (`AngleAxis.h:217-241`).
/// Eigen builds the angle-axis matrix from `sin`/`cos`, not the quaternion
/// matrix, so the rounding differs.
pub(super) fn angle_axis_transform(angle: f64, axis: [f64; 3]) -> Transform3d {
    let (sin, cos) = (
        crate::scalar_math::sin_f64(angle),
        crate::scalar_math::cos_f64(angle),
    );
    let sin_axis = axis.map(|value| sin * value);
    let cos1_axis = axis.map(|value| (1.0 - cos) * value);
    let mut tmp = cos1_axis[0] * axis[1];
    let mut rotation = [[0.0; 3]; 3];
    rotation[0][1] = tmp - sin_axis[2];
    rotation[1][0] = tmp + sin_axis[2];
    tmp = cos1_axis[0] * axis[2];
    rotation[0][2] = tmp + sin_axis[1];
    rotation[2][0] = tmp - sin_axis[1];
    tmp = cos1_axis[1] * axis[2];
    rotation[1][2] = tmp - sin_axis[0];
    rotation[2][1] = tmp + sin_axis[0];
    for index in 0..3 {
        rotation[index][index] = cos1_axis[index] * axis[index] + cos;
    }
    rotation_matrix_transform(rotation)
}

/// `Geometry::rotation_transform` (`Geometry.cpp:348-359`): the quaternion
/// `AngleAxis(z, Z) * AngleAxis(y, Y) * AngleAxis(x, X)`.
pub(super) fn rotation_transform(rotation: [f64; 3]) -> Transform3d {
    let q = Quaternion::from_angle_axis(rotation[2], [0.0, 0.0, 1.0])
        .mul(Quaternion::from_angle_axis(rotation[1], [0.0, 1.0, 0.0]))
        .mul(Quaternion::from_angle_axis(rotation[0], [1.0, 0.0, 0.0]));
    rotation_matrix_transform(q.to_rotation_matrix())
}

pub(crate) fn norm3([x, y, z]: [f64; 3]) -> f64 {
    (x * x + y * y + z * z).sqrt()
}

/// Eigen `MatrixBase::normalized` (`Core/Dot.h`).
pub(crate) fn normalized3(value: [f64; 3]) -> [f64; 3] {
    let norm = norm3(value);
    if norm > 0. {
        value.map(|component| component / norm)
    } else {
        value
    }
}

fn householder(x: [f64; 3]) -> ([f64; 2], f64) {
    let tail2 = x[1] * x[1] + x[2] * x[2];
    let c0 = x[0];
    if tail2 <= f64::MIN_POSITIVE {
        return ([0.0, 0.0], 0.0);
    }
    let mut beta = (c0 * c0 + tail2).sqrt();
    if c0 >= 0.0 {
        beta = -beta;
    }
    let d = c0 - beta;
    ([x[1] / d, x[2] / d], (beta - c0) / beta)
}

fn apply_householder(e: [f64; 2], tau: f64, y: &mut [f64; 3]) {
    if tau == 0.0 {
        return;
    }
    let t = (e[0] * y[1] + e[1] * y[2]) + y[0];
    y[0] -= tau * t;
    y[1] -= (tau * e[0]) * t;
    y[2] -= (tau * e[1]) * t;
}

fn two_vector_third_axis(v0: [f64; 3], v1: [f64; 3]) -> [f64; 3] {
    let scale = v0
        .iter()
        .chain(v1.iter())
        .map(|v| v.abs())
        .fold(0.0_f64, f64::max);
    let mut a = v0.map(|v| v / scale);
    let mut b = v1.map(|v| v / scale);
    if norm3(b) > norm3(a) {
        std::mem::swap(&mut a, &mut b);
    }
    let (e, tau0) = householder(a);
    apply_householder(e, tau0, &mut b);
    let (g, tau1) = householder([b[1], b[2], 0.0]);
    let mut q = [0.0, 0.0, 1.0];
    if tau1 != 0.0 {
        let t = g[0] * q[2] + q[1];
        q[1] -= tau1 * t;
        q[2] -= (tau1 * g[0]) * t;
    }
    if tau0 != 0.0 {
        let t = (e[0] * q[1] + e[1] * q[2]) + q[0];
        q[0] -= tau0 * t;
        q[1] -= (tau0 * e[0]) * t;
        q[2] -= (tau0 * e[1]) * t;
    }
    q
}

/// Eigen 5.0.1 `QuaternionBase::setFromTwoVectors` (`Quaternion.h:692-725`).
fn quaternion_from_two_vectors(from: [f64; 3], to: [f64; 3]) -> Quaternion {
    let a = normalized3(from);
    let b = normalized3(to);
    let c = b[0] * a[0] + b[1] * a[1] + b[2] * a[2];
    if c < -1. + 1e-12 {
        let axis = two_vector_third_axis(a, b);
        let w2 = (1. + c.max(-1.)) * 0.5;
        let scale = (1. - w2).sqrt();
        Quaternion {
            x: axis[0] * scale,
            y: axis[1] * scale,
            z: axis[2] * scale,
            w: w2.sqrt(),
        }
    } else {
        let axis = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        let s = ((1. + c) * 2.).sqrt();
        let inverse = 1. / s;
        Quaternion {
            x: axis[0] * inverse,
            y: axis[1] * inverse,
            z: axis[2] * inverse,
            w: s * 0.5,
        }
    }
}

pub(crate) fn two_vector_transform(from: [f64; 3], to: [f64; 3]) -> Transform3d {
    let [x, y, z] = quaternion_from_two_vectors(from, to).to_rotation_matrix();
    Transform3d::from_rows([
        [x[0], x[1], x[2], 0.],
        [y[0], y[1], y[2], 0.],
        [z[0], z[1], z[2], 0.],
        [0., 0., 0., 1.],
    ])
}

/// `Geometry::rotation_from_two_vectors` (`Geometry.cpp:416-424`) and
/// Eigen `Quaternion::setFromTwoVectors` / `AngleAxis::operator=`.
pub(super) fn rotation_from_two_vectors(
    from: [f64; 3],
    to: [f64; 3],
) -> ([f64; 3], f64, [[f64; 3]; 3]) {
    let matrix = quaternion_from_two_vectors(from, to).to_rotation_matrix();
    let q = Quaternion::from_rotation_matrix(matrix);
    let n = norm3([q.x, q.y, q.z]);
    let (axis, angle) = if n == 0. {
        ([1., 0., 0.], 0.)
    } else {
        let divisor = if q.w < 0. { -n } else { n };
        (
            [q.x / divisor, q.y / divisor, q.z / divisor],
            2. * atan2_f64(n, q.w.abs()),
        )
    };
    (axis, angle, matrix)
}

pub(super) fn angle_axis_euler(angle: f64, axis: [f64; 3]) -> [f64; 3] {
    let angles = euler_angles_210(Quaternion::from_angle_axis(angle, axis).to_rotation_matrix());
    [angles[2], angles[1], angles[0]]
}

/// `Geometry::scale_transform(const Vec3d&)` (`Geometry.cpp:377-392`).
pub(super) fn scale_transform(scale: [f64; 3]) -> Transform3d {
    let mut rows = *Transform3d::IDENTITY.as_matrix();
    for (axis, value) in scale.into_iter().enumerate() {
        rows[axis][axis] = value;
    }
    Transform3d::from_rows(rows)
}

/// `Geometry::translation_transform` (`Geometry.cpp:335-346`).
pub(super) fn translation_transform(translation: [f64; 3]) -> Transform3d {
    let mut rows = *Transform3d::IDENTITY.as_matrix();
    for (row, value) in translation.into_iter().enumerate() {
        rows[row][3] = value;
    }
    Transform3d::from_rows(rows)
}

/// `Transformation::get_rotation_by_quaternion` (`Geometry.cpp:481-489`):
/// `eulerAngles(2, 1, 0)` of the normalized quaternion, X and Z swapped.
pub(super) fn rotation_by_quaternion(transform: Transform3d) -> [f64; 3] {
    let m = transform.as_matrix();
    let linear = std::array::from_fn(|row| std::array::from_fn(|column| m[row][column]));
    let rotation = Quaternion::from_rotation_matrix(linear)
        .normalized()
        .to_rotation_matrix();
    let angles = euler_angles_210(rotation);
    [angles[2], angles[1], angles[0]]
}

/// `numext::hypot` (`Core/MathFunctionsImpl.h:150-170`): `p * sqrt(1 + (q / p)^2)`.
fn hypot(x: f64, y: f64) -> f64 {
    let (x, y) = (x.abs(), y.abs());
    if x.is_infinite() || y.is_infinite() {
        return f64::INFINITY;
    }
    if x.is_nan() || y.is_nan() {
        return f64::NAN;
    }
    let p = x.max(y);
    if p == 0.0 {
        return 0.0;
    }
    let qp = x.min(y) / p;
    p * (1.0 + qp * qp).sqrt()
}

/// `MatrixBase::eulerAngles(2, 1, 0)` (`EulerAngles.h:135-197`), the
/// Tait-Bryan branch with `odd = 1`, `i = 2`, `j = 1`, `k = 0`.
pub(super) fn euler_angles_210(m: [[f64; 3]; 3]) -> [f64; 3] {
    let (i, j, k) = (2, 1, 0);
    let mut res = [0.0; 3];
    res[0] = atan2_f64(m[j][k], m[k][k]);
    let c2 = hypot(m[i][i], m[i][j]);
    if res[0] < 0.0 {
        res[0] += std::f64::consts::PI;
        res[1] = atan2_f64(-m[i][k], -c2);
    } else {
        res[1] = atan2_f64(-m[i][k], c2);
    }
    let s1 = sin_f64(res[0]);
    let c1 = cos_f64(res[0]);
    res[2] = atan2_f64(s1 * m[k][i] - c1 * m[j][i], c1 * m[j][j] - s1 * m[k][j]);
    res
}

/// `Geometry::mat_around_a_point_rotate` (`Geometry.cpp:826-854`), including the
/// float `rotate_theta_radian` argument and the `T(pt) · R · T(-pt) · M` product.
pub(super) fn mat_around_a_point_rotate(
    matrix: Transform3d,
    point: [f64; 3],
    axis: [f64; 3],
    angle: f64,
) -> Transform3d {
    let r = Quaternion::from_angle_axis(angle as f32 as f64, axis)
        .normalized()
        .to_rotation_matrix();
    let m = matrix.as_matrix();
    let mut rows = [[0.0; 4]; 4];
    for row in 0..3 {
        rows[row][0] = r[row][0] * m[0][0] + r[row][1] * m[1][0] + r[row][2] * m[2][0];
        rows[row][1] = r[row][0] * m[0][1] + r[row][1] * m[1][1] + r[row][2] * m[2][1];
        rows[row][2] = r[row][0] * m[0][2] + r[row][1] * m[1][2] + r[row][2] * m[2][2];
        let dx = m[0][3] - point[0];
        let dy = m[1][3] - point[1];
        let dz = m[2][3] - point[2];
        rows[row][3] = point[row] + (r[row][0] * dx + r[row][1] * dy + r[row][2] * dz);
    }
    rows[3][3] = 1.0;
    Transform3d::from_rows(rows)
}
