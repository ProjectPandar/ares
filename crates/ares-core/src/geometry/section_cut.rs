//! `MeshClipper::recalculate_triangles` (`MeshUtils.cpp:241-370`): a closed or open mesh cut
//! by one plane, with its cut islands and triangulated caps.

use crate::mesh_slicer::{
    chain_lines_by_triangle_connectivity, index_mesh_edges, make_loops, slice_mesh_on_planes,
};
use crate::{CancelToken, Point3d, SliceError, Transform3d};

use super::{
    CoordinateScale, ExPolygon, FillRule, Point, Polygon, difference_ex, triangulate_expolygon_3d,
    union_ex,
};

const SCALE: CoordinateScale = CoordinateScale::Normal;

/// A clipping plane `normal · x = offset`; points with `normal · x > offset` are clipped.
#[derive(Clone, Copy, Debug)]
pub struct ClippingPlane {
    normal: [f64; 3],
    offset: f64,
}

impl ClippingPlane {
    pub fn new(normal: [f64; 3], offset: f64) -> Result<Self, SliceError> {
        let len = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        if !len.is_finite() || len == 0.0 {
            return Err(SliceError::InvalidInput(
                "section plane normal is zero".into(),
            ));
        }
        Ok(Self {
            normal: [normal[0] / len, normal[1] / len, normal[2] / len],
            offset,
        })
    }

    pub fn normal(&self) -> [f64; 3] {
        self.normal
    }

    pub fn offset(&self) -> f64 {
        self.offset
    }

    pub fn distance(&self, point: [f64; 3]) -> f64 {
        -self.normal[0] * point[0] - self.normal[1] * point[1] - self.normal[2] * point[2]
            + self.offset
    }
}

#[derive(Clone, Debug)]
pub struct SectionIsland {
    /// Region contour in the cut plane's 2D coordinates (millimetres), before the 0.001 lift.
    pub outline: Vec<[f64; 2]>,
    pub holes: Vec<Vec<[f64; 2]>>,
    /// World-space cap triangles, lifted 0.001 along the plane normal to avoid z-fighting.
    pub triangles: Vec<[[f32; 3]; 3]>,
}

#[derive(Clone, Debug)]
pub struct SectionCut {
    /// Plane-frame to world matrix (`MeshClipper::m_result->trafo`).
    pub matrix: [[f64; 4]; 4],
    pub islands: Vec<SectionIsland>,
}

/// The result of cutting `vertices`/`triangles` (in mesh coordinates) transformed to world by
/// `trafo` with `plane`; optional `limiting_plane` removes caps outside its half-space.
pub trait SectionVertex: Copy {
    fn position(self) -> [f64; 3];
}
impl SectionVertex for [f32; 3] {
    fn position(self) -> [f64; 3] {
        [f64::from(self[0]), f64::from(self[1]), f64::from(self[2])]
    }
}
impl SectionVertex for Point3d {
    fn position(self) -> [f64; 3] {
        [self.x, self.y, self.z]
    }
}

pub fn cut_mesh<V: SectionVertex>(
    vertices: &[V],
    triangles: &[[u32; 3]],
    trafo: [[f64; 4]; 4],
    plane: ClippingPlane,
    limiting_plane: Option<ClippingPlane>,
    fill: bool,
) -> Result<SectionCut, SliceError> {
    // World plane n · (M v) = offset -> local plane up · v = height_mesh.
    let (up, height_mesh) = local_plane(&plane, &trafo)?;
    let rotation = rotation_to_z(up)?;
    let slicing: Vec<[f32; 3]> = vertices
        .iter()
        .map(|&point| {
            let p = point.position();
            let v = rotate(rotation, p);
            let reciprocal = 1.0 / SCALE.factor();
            [
                (v[0] * reciprocal) as f32,
                (v[1] * reciprocal) as f32,
                v[2] as f32,
            ]
        })
        .collect();
    let topology = index_mesh_edges(triangles)
        .map_err(|_| SliceError::InvalidInput("section polygon out of range".into()))?;
    let cancel = CancelToken::new();
    let lines = slice_mesh_on_planes(
        &slicing,
        triangles,
        &[height_mesh as f32],
        &topology,
        &cancel,
    )?;
    let layer = lines.into_iter().next().unwrap_or_default();
    let loops = make_loops(chain_lines_by_triangle_connectivity(layer, &[]), 2_000_000);
    let mut expolys = union_ex(loops.polygons(), FillRule::NonZero)
        .map_err(|_| SliceError::InvalidInput("section polygon out of range".into()))?;
    // Inverse rotation: slicing frame (x,y,height_mesh) -> mesh coordinates.
    let plane_trafo = multiply(&trafo, &rotation_matrix(transpose(rotation)));
    if let Some(limiting) = limiting_plane {
        expolys = limit_expolys(expolys, &limiting, &plane_trafo, height_mesh, &plane)?;
    }
    let lifted = lift_matrix(&plane_trafo, plane.normal(), 0.001);
    let flip = determinant(&trafo) < 0.0;
    let mut islands = Vec::new();
    for exp in expolys {
        let outline = exp
            .contour()
            .points()
            .iter()
            .map(|p| [SCALE.unscale(p.x()), SCALE.unscale(p.y())])
            .collect();
        let holes = exp
            .holes()
            .iter()
            .map(|h| {
                h.points()
                    .iter()
                    .map(|p| [SCALE.unscale(p.x()), SCALE.unscale(p.y())])
                    .collect()
            })
            .collect();
        let mut cap_triangles = Vec::new();
        if fill {
            let cap = triangulate_expolygon_3d(&exp, height_mesh, flip, SCALE);
            for tri in cap.as_chunks::<3>().0 {
                let pts = tri.map(|p| {
                    let w = transform_point(lifted, [p[0], p[1], height_mesh]);
                    [w[0] as f32, w[1] as f32, w[2] as f32]
                });
                cap_triangles.push(pts);
            }
        }
        islands.push(SectionIsland {
            outline,
            holes,
            triangles: cap_triangles,
        });
    }
    Ok(SectionCut {
        matrix: plane_trafo,
        islands,
    })
}

fn local_plane(
    plane: &ClippingPlane,
    matrix: &[[f64; 4]; 4],
) -> Result<([f64; 3], f64), SliceError> {
    let m = matrix;
    let n = plane.normal();
    let raw = [
        m[0][0] * n[0] + m[1][0] * n[1] + m[2][0] * n[2],
        m[0][1] * n[0] + m[1][1] * n[1] + m[2][1] * n[2],
        m[0][2] * n[0] + m[1][2] * n[1] + m[2][2] * n[2],
    ];
    let len = (raw[0] * raw[0] + raw[1] * raw[1] + raw[2] * raw[2]).sqrt();
    if len == 0.0 || !len.is_finite() {
        return Err(SliceError::InvalidInput("singular section plane".into()));
    }
    let up = [raw[0] / len, raw[1] / len, raw[2] / len];
    let t = [m[0][3], m[1][3], m[2][3]];
    let height = (plane.offset() - (n[0] * t[0] + n[1] * t[1] + n[2] * t[2])) / len;
    Ok((up, height))
}

fn limit_expolys(
    mut expolys: Vec<ExPolygon>,
    limiting: &ClippingPlane,
    plane_trafo: &[[f64; 4]; 4],
    height_mesh: f64,
    plane: &ClippingPlane,
) -> Result<Vec<ExPolygon>, SliceError> {
    let normal_old = limiting.normal();
    let m = plane_trafo;
    let normal_new = normalize([
        m[0][0] * normal_old[0] + m[1][0] * normal_old[1] + m[2][0] * normal_old[2],
        m[0][1] * normal_old[0] + m[1][1] * normal_old[1] + m[2][1] * normal_old[2],
        m[0][2] * normal_old[0] + m[1][2] * normal_old[1] + m[2][2] * normal_old[2],
    ]);
    let plane_offset = limiting.offset();
    let mut pt = [0.0; 3];
    if normal_old[2].abs() > 0.5 {
        pt[2] = -plane_offset / normal_old[2];
    } else if normal_old[1].abs() > 0.5 {
        pt[1] = -plane_offset / normal_old[1];
    } else {
        pt[0] = -plane_offset / normal_old[0];
    }
    let inverse = Transform3d::from_rows(*m)
        .try_inverse_affine()
        .ok_or_else(|| SliceError::InvalidInput("singular limiting plane".into()))?;
    let p = inverse.transform_point(Point3d::new(pt[0], pt[1], pt[2]));
    let pt = [p.x, p.y, p.z];
    let offset = -(normal_new[0] * pt[0] + normal_new[1] * pt[1] + normal_new[2] * pt[2]);
    let cut_normal = plane.normal();
    if (normal_old[0] * cut_normal[0]
        + normal_old[1] * cut_normal[1]
        + normal_old[2] * cut_normal[2])
        .abs()
        > 0.99
    {
        let dot = normal_old[0] * cut_normal[0]
            + normal_old[1] * cut_normal[1]
            + normal_old[2] * cut_normal[2];
        if dot < 0.0 && offset < height_mesh {
            expolys.clear();
        }
        return Ok(expolys);
    }
    let len = normal_new[0].hypot(normal_new[1]);
    if len == 0.0 {
        return Ok(Vec::new());
    }
    let a = normal_new[0] / len;
    let b = normal_new[1] / len;
    let e = (normal_new[2] * height_mesh + offset) / len;
    let mut angle = if b != 0.0 {
        (-a / b).atan()
    } else if a < 0.0 {
        -0.5 * std::f64::consts::PI
    } else {
        0.5 * std::f64::consts::PI
    };
    if b > 0.0 {
        angle += std::f64::consts::PI;
    }
    let factor = SCALE.factor();
    let max_coord = i64::MAX as f64 / 2.0;
    let size = ((max_coord - (e * a).abs().max((e * b).abs()) / factor) / 4.0).round() as i64;
    let mut pg = Polygon::new(vec![
        Point::new(-size, 0),
        Point::new(size, 0),
        Point::new(size, 2 * size),
        Point::new(-size, 2 * size),
    ]);
    pg.rotate(angle.cos(), angle.sin());
    let tx = (-e * a / factor).round() as i64;
    let ty = (-e * b / factor).round() as i64;
    let points: Vec<Point> = pg
        .points()
        .iter()
        .map(|p| Point::new(p.x() + tx, p.y() + ty))
        .collect();
    let ep = vec![ExPolygon::new(Polygon::new(points), Vec::new())];
    Ok(difference_ex(&expolys, &ep)
        .map_err(|_| SliceError::InvalidInput("section polygon out of range".into()))?)
}

fn rotation_to_z(up: [f64; 3]) -> Result<[[f64; 3]; 3], SliceError> {
    let a = normalize(up);
    let b = [0.0, 0.0, 1.0];
    let v = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    let c = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let s2 = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if c < -1.0 + 1e-12 {
        // Eigen's JacobiSVD null axis, a half turn about a horizontal axis (maps up -> +Z).
        let helper = if a[0].abs() <= a[1].abs() && a[0].abs() <= a[2].abs() {
            [1.0, 0.0, 0.0]
        } else if a[1].abs() <= a[2].abs() {
            [0.0, 1.0, 0.0]
        } else {
            [0.0, 0.0, 1.0]
        };
        let d = a[0] * helper[0] + a[1] * helper[1] + a[2] * helper[2];
        let axis = normalize([
            helper[0] - a[0] * d,
            helper[1] - a[1] * d,
            helper[2] - a[2] * d,
        ]);
        let mut r = identity3();
        for i in 0..3 {
            for j in 0..3 {
                r[i][j] = 2.0 * axis[i] * axis[j] - if i == j { 1.0 } else { 0.0 };
            }
        }
        return Ok(r);
    }
    if s2 == 0.0 {
        return Ok(identity3());
    }
    let k = [[0.0, -v[2], v[1]], [v[2], 0.0, -v[0]], [-v[1], v[0], 0.0]];
    let mut r = identity3();
    for i in 0..3 {
        for j in 0..3 {
            let k2 = k[i][0] * k[0][j] + k[i][1] * k[1][j] + k[i][2] * k[2][j];
            r[i][j] += k[i][j] + k2 * ((1.0 - c) / s2);
        }
    }
    Ok(r)
}

fn rotate(r: [[f64; 3]; 3], p: [f64; 3]) -> [f64; 3] {
    [
        r[0][0] * p[0] + r[0][1] * p[1] + r[0][2] * p[2],
        r[1][0] * p[0] + r[1][1] * p[1] + r[1][2] * p[2],
        r[2][0] * p[0] + r[2][1] * p[1] + r[2][2] * p[2],
    ]
}

fn transpose(r: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    std::array::from_fn(|i| std::array::from_fn(|j| r[j][i]))
}

fn rotation_matrix(r: [[f64; 3]; 3]) -> [[f64; 4]; 4] {
    let mut m = identity4();
    for i in 0..3 {
        for j in 0..3 {
            m[i][j] = r[i][j];
        }
    }
    m
}

fn multiply(a: &[[f64; 4]; 4], b: &[[f64; 4]; 4]) -> [[f64; 4]; 4] {
    let mut out = [[0.0; 4]; 4];
    for i in 0..4 {
        for j in 0..4 {
            out[i][j] = (0..4).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    out
}

fn lift_matrix(m: &[[f64; 4]; 4], normal: [f64; 3], distance: f64) -> [[f64; 4]; 4] {
    let mut out = *m;
    for i in 0..3 {
        out[i][3] += normal[i] * distance;
    }
    out
}

fn transform_point(m: [[f64; 4]; 4], p: [f64; 3]) -> [f64; 3] {
    [
        m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2] + m[0][3],
        m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2] + m[1][3],
        m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2] + m[2][3],
    ]
}

fn determinant(m: &[[f64; 4]; 4]) -> f64 {
    let a = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]);
    let b = m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]);
    let c = m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    a - b + c
}

fn identity3() -> [[f64; 3]; 3] {
    [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
}

fn identity4() -> [[f64; 4]; 4] {
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

fn normalize(v: [f64; 3]) -> [f64; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / l, v[1] / l, v[2] / l]
}

#[cfg(test)]
mod tests;
