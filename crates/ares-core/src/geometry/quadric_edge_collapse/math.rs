//! Scalar and vector arithmetic matching Eigen's fixed 3-vector operations and
//! the quadric error algebra of `QuadricEdgeCollapse.cpp`.

pub(super) type Vec3f = [f32; 3];
pub(super) type Vec3d = [f64; 3];

#[inline]
pub(super) fn sub_f(a: Vec3f, b: Vec3f) -> Vec3f {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
pub(super) fn dot_f(a: Vec3f, b: Vec3f) -> f32 {
    let p = [a[0] * b[0], a[1] * b[1], a[2] * b[2]];
    p[0] + (p[1] + p[2])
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
pub(super) fn normalize_f(v: &mut Vec3f) {
    let z = v[0] * v[0] + (v[1] * v[1] + v[2] * v[2]);
    if z > 0.0 {
        let d = z.sqrt();
        v[0] /= d;
        v[1] /= d;
        v[2] /= d;
    }
}

#[inline]
pub(super) fn cast_double(v: Vec3f) -> Vec3d {
    [f64::from(v[0]), f64::from(v[1]), f64::from(v[2])]
}

#[inline]
pub(super) fn cast_float(v: Vec3d) -> Vec3f {
    [v[0] as f32, v[1] as f32, v[2] as f32]
}

#[inline]
pub(super) fn sub_d(a: Vec3d, b: Vec3d) -> Vec3d {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
pub(super) fn add_d(a: Vec3d, b: Vec3d) -> Vec3d {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
pub(super) fn scale_d(a: Vec3d, s: f64) -> Vec3d {
    [a[0] * s, a[1] * s, a[2] * s]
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
pub(super) fn normalize_d(v: &mut Vec3d) {
    let z = (v[0] * v[0] + v[1] * v[1]) + v[2] * v[2];
    if z > 0.0 {
        let d = z.sqrt();
        v[0] /= d;
        v[1] /= d;
        v[2] /= d;
    }
}

/// `QuadricEdgeCollapse::SymMat`: ten double coefficients of a symmetric 4x4.
#[derive(Clone, Copy, Default)]
pub(super) struct SymMat(pub [f64; 10]);

impl SymMat {
    pub(super) fn plane(a: f64, b: f64, c: f64, d: f64) -> Self {
        Self([
            a * a,
            a * b,
            a * c,
            a * d,
            b * b,
            b * c,
            b * d,
            c * c,
            c * d,
            d * d,
        ])
    }

    #[inline]
    fn at(&self, index: usize) -> f64 {
        self.0[index]
    }

    pub(super) fn det(
        &self,
        a11: usize,
        a12: usize,
        a13: usize,
        a21: usize,
        a22: usize,
        a23: usize,
        a31: usize,
        a32: usize,
        a33: usize,
    ) -> f64 {
        self.at(a11) * self.at(a22) * self.at(a33)
            + self.at(a13) * self.at(a21) * self.at(a32)
            + self.at(a12) * self.at(a23) * self.at(a31)
            - self.at(a13) * self.at(a22) * self.at(a31)
            - self.at(a11) * self.at(a23) * self.at(a32)
            - self.at(a12) * self.at(a21) * self.at(a33)
    }

    pub(super) fn add_assign(&mut self, other: &SymMat) {
        for i in 0..10 {
            self.0[i] += other.0[i];
        }
    }
}

#[inline]
pub(super) fn create_normal(triangle: [u32; 3], vertices: &[Vec3f]) -> Vec3d {
    let v0 = cast_double(vertices[triangle[0] as usize]);
    let v1 = cast_double(vertices[triangle[1] as usize]);
    let v2 = cast_double(vertices[triangle[2] as usize]);
    let mut n = cross_d(sub_d(v1, v0), sub_d(v2, v0));
    normalize_d(&mut n);
    n
}

#[inline]
pub(super) fn calculate_determinant(q: &SymMat) -> f64 {
    q.det(0, 1, 2, 1, 4, 5, 2, 5, 7)
}

pub(super) fn calculate_vertex_from_det(det: f64, q: &SymMat) -> Vec3d {
    let det_1 = -1.0 / det;
    let det_x = q.det(1, 2, 3, 4, 5, 6, 5, 7, 8);
    let det_y = q.det(0, 2, 3, 1, 5, 6, 2, 7, 8);
    let det_z = q.det(0, 1, 3, 1, 4, 6, 2, 5, 8);
    [det_1 * det_x, -det_1 * det_y, det_1 * det_z]
}

pub(super) fn create_vertices(id_v1: u32, id_v2: u32, vertices: &[Vec3f]) -> [Vec3d; 3] {
    let v0 = cast_double(vertices[id_v1 as usize]);
    let v1 = cast_double(vertices[id_v2 as usize]);
    let vm = scale_d(add_d(v0, v1), 0.5);
    [v0, v1, vm]
}

pub(super) fn vertices_error(q: &SymMat, vertices: &[Vec3d; 3]) -> [f64; 3] {
    [
        vertex_error(q, vertices[0]),
        vertex_error(q, vertices[1]),
        vertex_error(q, vertices[2]),
    ]
}

pub(super) fn calculate_error_scalar(
    id_v1: u32,
    id_v2: u32,
    q: &SymMat,
    vertices: &[Vec3f],
) -> f64 {
    let det = calculate_determinant(q);
    if det.abs() < f64::EPSILON {
        let verts = create_vertices(id_v1, id_v2, vertices);
        let errors = vertices_error(q, &verts);
        let mut best = errors[0];
        for &value in &errors[1..] {
            if value < best {
                best = value;
            }
        }
        best
    } else {
        let vertex = calculate_vertex_from_det(det, q);
        vertex_error(q, vertex)
    }
}

pub(super) fn calculate_vertex(id_v1: u32, id_v2: u32, q: &SymMat, vertices: &[Vec3f]) -> Vec3f {
    let det = calculate_determinant(q);
    if det.abs() < f64::EPSILON {
        let verts = create_vertices(id_v1, id_v2, vertices);
        let errors = vertices_error(q, &verts);
        let mut best = 0usize;
        for index in 1..3 {
            if errors[index] < errors[best] {
                best = index;
            }
        }
        return cast_float(verts[best]);
    }
    cast_float(calculate_vertex_from_det(det, q))
}

pub(super) fn vertex_error(q: &SymMat, vertex: Vec3d) -> f64 {
    let [x, y, z] = vertex;
    q.at(0) * x * x
        + 2.0 * q.at(1) * x * y
        + 2.0 * q.at(2) * x * z
        + 2.0 * q.at(3) * x
        + q.at(4) * y * y
        + 2.0 * q.at(5) * y * z
        + 2.0 * q.at(6) * y
        + q.at(7) * z * z
        + 2.0 * q.at(8) * z
        + q.at(9)
}

pub(super) fn create_quadric(triangle: [u32; 3], n: Vec3d, vertices: &[Vec3f]) -> SymMat {
    let v0 = cast_double(vertices[triangle[0] as usize]);
    SymMat::plane(n[0], n[1], n[2], -dot_d(n, v0))
}

pub(super) fn calculate_3errors(
    triangle: [u32; 3],
    vertices: &[Vec3f],
    v_infos: &[VertexInfo],
) -> Vec3d {
    let mut error = [0.0; 3];
    for j in 0..3 {
        let j2 = if j == 2 { 0 } else { j + 1 };
        let vi0 = triangle[j];
        let vi1 = triangle[j2];
        let mut q = v_infos[vi0 as usize].q;
        q.add_assign(&v_infos[vi1 as usize].q);
        error[j] = calculate_error_scalar(vi0, vi1, &q, vertices);
    }
    error
}

pub(super) fn calculate_error_triangle(
    ti: u32,
    triangle: [u32; 3],
    vertices: &[Vec3f],
    v_infos: &[VertexInfo],
    min_index: &mut u8,
) -> Error {
    let error = calculate_3errors(triangle, vertices, v_infos);
    *min_index = if error[0] < error[1] {
        if error[0] < error[2] { 0 } else { 2 }
    } else if error[1] < error[2] {
        1
    } else {
        2
    };
    Error::new(error[*min_index as usize] as f32, ti)
}

#[derive(Clone, Copy)]
pub(super) struct Error {
    pub(super) value: f32,
    pub(super) triangle_index: u32,
}

impl Default for Error {
    fn default() -> Self {
        Self {
            value: -1.0,
            triangle_index: 0,
        }
    }
}

impl Error {
    pub(super) fn new(value: f32, triangle_index: u32) -> Self {
        Self {
            value,
            triangle_index,
        }
    }
}

use super::types::VertexInfo;
