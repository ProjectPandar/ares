use super::types::Vec3;

#[derive(Clone, Copy, Debug)]
pub struct Vec2(pub [f64; 2]);

impl Vec2 {
    pub const fn new(x: f64, y: f64) -> Self {
        Self([x, y])
    }
    pub fn minus(self, o: Self) -> Self {
        Self([self.0[0] - o.0[0], self.0[1] - o.0[1]])
    }
    pub fn plus(self, o: Self) -> Self {
        Self([self.0[0] + o.0[0], self.0[1] + o.0[1]])
    }
    pub fn scale(self, s: f64) -> Self {
        Self([self.0[0] * s, self.0[1] * s])
    }
    pub fn dot(self, o: Self) -> f64 {
        self.0[0] * o.0[0] + self.0[1] * o.0[1]
    }
    pub fn squared_norm(self) -> f64 {
        self.dot(self)
    }
    pub fn norm(self) -> f64 {
        self.squared_norm().sqrt()
    }
    pub fn div_by(self, s: f64) -> Self {
        Self([self.0[0] / s, self.0[1] / s])
    }
    pub fn normalized(self) -> Self {
        let z = self.squared_norm();
        if z > 0.0 { self.div_by(z.sqrt()) } else { self }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Hyperplane3 {
    pub normal: Vec3,
    pub offset: f64,
}

impl Hyperplane3 {
    pub fn new(normal: Vec3, origin: Vec3) -> Self {
        Self {
            normal,
            offset: -normal.dot(origin),
        }
    }
    pub fn signed_distance(&self, p: Vec3) -> f64 {
        self.normal.dot(p) + self.offset
    }
    pub fn abs_distance(&self, p: Vec3) -> f64 {
        self.signed_distance(p).abs()
    }
    pub fn projection(&self, p: Vec3) -> Vec3 {
        p.minus(self.normal.scale(self.signed_distance(p)))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Hyperplane2 {
    pub normal: Vec2,
    pub offset: f64,
}

impl Hyperplane2 {
    /// Eigen `Hyperplane<double, 2>::Through(p0, p1)`.
    pub fn through(p0: Vec2, p1: Vec2) -> Self {
        let normal = p1.minus(p0).unit_orthogonal();
        Self {
            normal,
            offset: -p0.dot(normal),
        }
    }
    /// Eigen `Hyperplane<double, 2>::intersection`.
    pub fn intersection(&self, other: &Self) -> Vec2 {
        let det = self.normal.0[0] * other.normal.0[1] - self.normal.0[1] * other.normal.0[0];
        if det * det <= 1e-24 {
            if self.normal.0[1].abs() > self.normal.0[0].abs() {
                Vec2::new(
                    self.normal.0[1],
                    -self.offset / self.normal.0[1] - self.normal.0[0],
                )
            } else {
                Vec2::new(
                    -self.offset / self.normal.0[0] - self.normal.0[1],
                    self.normal.0[0],
                )
            }
        } else {
            let invdet = 1.0 / det;
            Vec2::new(
                invdet * (self.normal.0[1] * other.offset - other.normal.0[1] * self.offset),
                invdet * (other.normal.0[0] * self.offset - self.normal.0[0] * other.offset),
            )
        }
    }
}

impl Vec2 {
    pub fn unit_orthogonal(self) -> Self {
        Vec2::new(-self.0[1], self.0[0]).normalized()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Line3 {
    pub origin: Vec3,
    pub direction: Vec3,
}

impl Line3 {
    pub fn through(p0: Vec3, p1: Vec3) -> Self {
        Self {
            origin: p0,
            direction: p1.minus(p0).normalized(),
        }
    }
    pub fn from_origin_direction(origin: Vec3, direction: Vec3) -> Self {
        Self { origin, direction }
    }
    pub fn squared_distance(&self, p: Vec3) -> f64 {
        let diff = p.minus(self.origin);
        diff.minus(self.direction.scale(self.direction.dot(diff)))
            .squared_norm()
    }
    pub fn distance(&self, p: Vec3) -> f64 {
        self.squared_distance(p).sqrt()
    }
    pub fn projection(&self, p: Vec3) -> Vec3 {
        self.origin.plus(
            self.direction
                .scale(self.direction.dot(p.minus(self.origin))),
        )
    }
    pub fn point_at(&self, t: f64) -> Vec3 {
        self.origin.plus(self.direction.scale(t))
    }
    pub fn intersection_parameter(&self, plane: &Hyperplane3) -> f64 {
        -(plane.offset + plane.normal.dot(self.origin)) / plane.normal.dot(self.direction)
    }
    pub fn intersection_point(&self, plane: &Hyperplane3) -> Vec3 {
        self.point_at(self.intersection_parameter(plane))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Quaternion {
    pub w: f64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Quaternion {
    /// Eigen `QuaternionBase::setFromTwoVectors(a, b)`.
    pub fn from_two_vectors(a: Vec3, b: Vec3) -> Self {
        let v0 = a.normalized();
        let v1 = b.normalized();
        let mut c = v1.dot(v0);
        if c < -1.0 + 1e-12 {
            c = c.max(-1.0);
            let axis = svd_opposite_axis(v0);
            let w2 = (1.0 + c) * 0.5;
            let w = w2.sqrt();
            let s = (1.0 - w2).sqrt();
            return Self {
                w,
                x: axis.0[0] * s,
                y: axis.0[1] * s,
                z: axis.0[2] * s,
            };
        }
        let axis = v0.cross(v1);
        let s = ((1.0 + c) * 2.0).sqrt();
        let invs = 1.0 / s;
        Self {
            w: s * 0.5,
            x: axis.0[0] * invs,
            y: axis.0[1] * invs,
            z: axis.0[2] * invs,
        }
    }
    pub fn inverse(&self) -> Self {
        let n2 = (self.x * self.x + self.z * self.z) + (self.y * self.y + self.w * self.w);
        if n2 > 0.0 {
            Self {
                w: self.w / n2,
                x: -self.x / n2,
                y: -self.y / n2,
                z: -self.z / n2,
            }
        } else {
            Self {
                w: 0.0,
                x: 0.0,
                y: 0.0,
                z: 0.0,
            }
        }
    }
    pub fn rotate_vec(&self, v: Vec3) -> Vec3 {
        let qv = Vec3::new(self.x, self.y, self.z);
        let mut uv = qv.cross(v);
        uv = uv.plus(uv);
        v.plus(uv.scale(self.w)).plus(qv.cross(uv))
    }
    pub fn to_rotation_matrix(&self) -> [[f64; 3]; 3] {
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
}

pub fn mat3_vec(m: [[f64; 3]; 3], v: Vec3) -> Vec3 {
    Vec3::new(
        (m[0][0] * v.0[0] + m[0][1] * v.0[1]) + m[0][2] * v.0[2],
        (m[1][0] * v.0[0] + m[1][1] * v.0[1]) + m[1][2] * v.0[2],
        (m[2][0] * v.0[0] + m[2][1] * v.0[1]) + m[2][2] * v.0[2],
    )
}

fn cofactor3(m: [[f64; 3]; 3], i: usize, j: usize) -> f64 {
    let i1 = (i + 1) % 3;
    let i2 = (i + 2) % 3;
    let j1 = (j + 1) % 3;
    let j2 = (j + 2) % 3;
    m[i1][j1] * m[i2][j2] - m[i1][j2] * m[i2][j1]
}

pub fn inverse3(m: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let c0 = [cofactor3(m, 0, 0), cofactor3(m, 1, 0), cofactor3(m, 2, 0)];
    let det = (c0[0] * m[0][0] + c0[1] * m[1][0]) + c0[2] * m[2][0];
    let invdet = 1.0 / det;
    let mut result = [[0.0; 3]; 3];
    result[0] = [c0[0] * invdet, c0[1] * invdet, c0[2] * invdet];
    result[1][0] = cofactor3(m, 0, 1) * invdet;
    result[1][1] = cofactor3(m, 1, 1) * invdet;
    result[2][0] = cofactor3(m, 0, 2) * invdet;
    result[1][2] = cofactor3(m, 2, 1) * invdet;
    result[2][1] = cofactor3(m, 1, 2) * invdet;
    result[2][2] = cofactor3(m, 2, 2) * invdet;
    result
}

fn svd_opposite_axis(v0: Vec3) -> Vec3 {
    // Eigen JacobiSVD<Matrix<double,2,3>, ComputeFullV> on rows [v0; -v0].
    // For the axis-aligned normals the exact sign/axis is the column of V.
    let abs = v0.abs();
    if abs.0[0] >= abs.0[1] && abs.0[0] >= abs.0[2] {
        Vec3::new(0.0, -v0.0[2], v0.0[1]).normalized()
    } else if abs.0[1] >= abs.0[2] {
        Vec3::new(-v0.0[2], 0.0, v0.0[0]).normalized()
    } else {
        Vec3::new(1.0, 0.0, 0.0)
    }
}

pub fn orthonormal_basis(v: Vec3) -> [Vec3; 3] {
    let mut ret = [Vec3::ZERO; 3];
    ret[2] = v.normalized();
    let abs = ret[2].abs();
    let index = if abs.0[0] >= abs.0[1] && abs.0[0] >= abs.0[2] {
        0
    } else if abs.0[1] >= abs.0[2] {
        1
    } else {
        2
    };
    ret[0] = match index {
        0 => Vec3::new(ret[2].y(), -ret[2].x(), 0.0).normalized(),
        1 => Vec3::new(0.0, ret[2].z(), -ret[2].y()).normalized(),
        _ => Vec3::new(-ret[2].z(), 0.0, ret[2].x()).normalized(),
    };
    ret[1] = ret[2].cross(ret[0]).normalized();
    ret
}

pub fn get_orthogonal(v: Vec3, unit_length: bool) -> Vec3 {
    let cmax = [v.0[0].abs(), v.0[1].abs(), v.0[2].abs()];
    let mut imax = 0;
    for i in 1..3 {
        if cmax[i] > cmax[imax] {
            imax = i;
        }
    }
    let mut inext = imax + 1;
    if inext == 3 {
        inext = 0;
    }
    let mut result = Vec3::ZERO;
    result.0[imax] = v.0[inext];
    result.0[inext] = -v.0[imax];
    if unit_length {
        let sqr = result.0[imax] * result.0[imax] + result.0[inext] * result.0[inext];
        let inv = 1.0 / sqr.sqrt();
        result.0[imax] *= inv;
        result.0[inext] *= inv;
    }
    result
}

/// Eigen `Quaterniond` rotation used by `extract_features`: plane normal -> +Z.
pub fn plane_to_z(normal: Vec3) -> Quaternion {
    Quaternion::from_two_vectors(normal, Vec3::new(0.0, 0.0, 1.0))
}
