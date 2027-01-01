//! `MeshClipper::recalculate_triangles` (`MeshUtils.cpp:241-370`): a closed or open mesh cut
//! by one plane, with its cut islands and triangulated caps.

use crate::mesh_slicer::{
    chain_lines_by_triangle_connectivity, coplanar_edges, index_mesh_edges, make_loops,
    slice_mesh_on_plane_ordered,
};
use crate::plater::eigen::{norm3, normalized3, two_vector_transform};
use crate::{CancelToken, Point3d, SliceError, Transform3d};

use super::{
    CoordinateScale, ExPolygon, FillRule, JoinType, Point, Polygon, difference_ex,
    fixed_gcc_sort_by, offset_expolygons, triangulate_expolygon_3d, union_ex,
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
    /// World-space ring triangles 0.4 mm outside the outline, lifted 0.003 along the normal.
    pub contour: Vec<[[f32; 3]; 3]>,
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

/// The optional limiting plane and whether cut caps are triangulated.
#[derive(Clone, Copy, Debug)]
pub struct SectionCutOptions {
    pub limiting_plane: Option<ClippingPlane>,
    pub fill: bool,
    pub contour_width: f64,
}

pub fn cut_mesh<V: SectionVertex>(
    vertices: &[V],
    triangles: &[[u32; 3]],
    trafo: [[f64; 4]; 4],
    plane: ClippingPlane,
    options: SectionCutOptions,
) -> Result<SectionCut, SliceError> {
    let SectionCutOptions {
        limiting_plane,
        fill,
        contour_width,
    } = options;
    // World plane n · (M v) = offset -> local plane up · v = height_mesh (float in the original).
    let (up, height_mesh) = local_plane(&plane, &trafo)?;
    let slice_trafo = two_vector_transform(up, [0.0, 0.0, 1.0]);
    let result_trafo = two_vector_transform([0.0, 0.0, 1.0], up);
    let matrix = Transform3d::from_rows(trafo);
    let plane_trafo = matrix.then(result_trafo);
    let plane_rows = *plane_trafo.as_matrix();
    let mut slicing = Vec::with_capacity(vertices.len());
    let mut rotated = Vec::with_capacity(vertices.len());
    for &point in vertices {
        let p = point.position();
        let p = [
            f64::from(p[0] as f32),
            f64::from(p[1] as f32),
            f64::from(p[2] as f32),
        ];
        let q = slice_trafo.transform_point(Point3d::new(p[0], p[1], p[2]));
        rotated.push([q.x, q.y, q.z]);
        let s = if slice_trafo == Transform3d::IDENTITY {
            [p[0] as f32 / 1e-6_f32, p[1] as f32 / 1e-6_f32, p[2] as f32]
        } else {
            slice_trafo
                .prescaled_xy(SCALE.factor())
                .transform_point_f32(Point3d::new(p[0], p[1], p[2]))
        };
        slicing.push(s);
    }
    let topology = index_mesh_edges(triangles)
        .map_err(|_| SliceError::InvalidInput("section polygon out of range".into()))?;
    let coplanar = coplanar_edges(&rotated, triangles, &topology, SCALE.factor());
    let cancel = CancelToken::new();
    let layer = slice_mesh_on_plane_ordered(&slicing, triangles, height_mesh, &topology, &cancel)?;
    let loops = make_loops(
        chain_lines_by_triangle_connectivity(layer, &coplanar),
        2_000_000,
    );
    let mut expolys = union_ex(loops.polygons(), FillRule::NonZero)
        .map_err(|_| SliceError::InvalidInput("section polygon out of range".into()))?;
    if let Some(limiting) = limiting_plane {
        expolys = limit_expolys(
            expolys,
            &limiting,
            &plane_rows,
            f64::from(height_mesh),
            &plane,
        )?;
    }
    let normal = normalized3(plane.normal());
    let lifted = lift_matrix(&plane_rows, normal, 0.001);
    let lifted_contour = lift_matrix(&plane_rows, normal, 0.003);
    let flip = Transform3d::from_rows(trafo).linear_determinant() < 0.0;
    let scale_x =
        (plane_rows[0][0].powi(2) + plane_rows[1][0].powi(2) + plane_rows[2][0].powi(2)).sqrt();
    let scale_y =
        (plane_rows[0][1].powi(2) + plane_rows[1][1].powi(2) + plane_rows[2][1].powi(2)).sqrt();
    let mut scored = Vec::new();
    for exp in expolys {
        let centroid = exp.contour().centroid();
        let w = Transform3d::from_rows(plane_rows).transform_point(Point3d::new(
            SCALE.unscale(centroid.x()),
            SCALE.unscale(centroid.y()),
            0.0,
        ));
        let hash = exp.contour().points().len() as u64
            + (100.0 * w.x).abs() as u64
            + (100.0 * w.y).abs() as u64
            + (100.0 * w.z).abs() as u64;
        let outline: Vec<[f64; 2]> = exp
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
        let cap_triangles = cap_triangles(&exp, fill, flip, &lifted, height_mesh);
        let contour = if contour_width != 0.0 && !outline.is_empty() {
            contour_triangles(
                &exp,
                contour_width,
                &ContourParams {
                    scale_x,
                    scale_y,
                    flip,
                    lifted: &lifted_contour,
                    height_mesh,
                },
            )?
        } else {
            Vec::new()
        };
        scored.push((
            hash,
            SectionIsland {
                outline,
                holes,
                triangles: cap_triangles,
                contour,
            },
        ));
    }
    fixed_gcc_sort_by(&mut scored, |a, b| a.0 < b.0);
    let islands = scored.into_iter().map(|(_, island)| island).collect();
    Ok(SectionCut {
        matrix: plane_rows,
        islands,
    })
}

fn cap_triangles(
    exp: &ExPolygon,
    fill: bool,
    flip: bool,
    lifted: &[[f64; 4]; 4],
    height_mesh: f32,
) -> Vec<[[f32; 3]; 3]> {
    if !fill {
        return Vec::new();
    }
    let cap = triangulate_expolygon_3d(exp, 0.0, flip, SCALE);
    let lifted = Transform3d::from_rows(*lifted);
    cap.as_chunks::<3>()
        .0
        .iter()
        .map(|tri| {
            tri.map(|p| {
                let w = lifted.transform_point(Point3d::new(
                    f64::from(p[0] as f32),
                    f64::from(p[1] as f32),
                    f64::from(height_mesh),
                ));
                [w.x as f32, w.y as f32, w.z as f32]
            })
        })
        .collect()
}

fn scaled_expolygon(exp: &ExPolygon, sx: f64, sy: f64) -> ExPolygon {
    let scale_polygon = |polygon: &Polygon| {
        Polygon::new(
            polygon
                .points()
                .iter()
                .map(|p| {
                    Point::new(
                        (p.x() as f64 * sx).round() as i64,
                        (p.y() as f64 * sy).round() as i64,
                    )
                })
                .collect(),
        )
    };
    ExPolygon::new(
        scale_polygon(exp.contour()),
        exp.holes().iter().map(scale_polygon).collect(),
    )
}

struct ContourParams<'a> {
    scale_x: f64,
    scale_y: f64,
    flip: bool,
    lifted: &'a [[f64; 4]; 4],
    height_mesh: f32,
}

fn contour_triangles(
    exp: &ExPolygon,
    width: f64,
    params: &ContourParams<'_>,
) -> Result<Vec<[[f32; 3]; 3]>, SliceError> {
    let sx = if params.scale_x > 0.0 && params.scale_x.is_finite() {
        params.scale_x
    } else {
        1.0
    };
    let sy = if params.scale_y > 0.0 && params.scale_y.is_finite() {
        params.scale_y
    } else {
        1.0
    };
    let exp_copy = scaled_expolygon(exp, sx, sy);
    let delta = (width / SCALE.factor()) as f32;
    let expanded = offset_expolygons(std::slice::from_ref(&exp_copy), delta, JoinType::Miter, 3.0)
        .map_err(|_| SliceError::InvalidInput("cut section contour offset failed".into()))?;
    let rings = difference_ex(&expanded, std::slice::from_ref(&exp_copy))
        .map_err(|_| SliceError::InvalidInput("cut section contour difference failed".into()))?;
    let inv_x = 1.0 / sx;
    let inv_y = 1.0 / sy;
    let mut out = Vec::new();
    for ring in rings {
        let unscaled = scaled_expolygon(&ring, inv_x, inv_y);
        out.extend(cap_triangles(
            &unscaled,
            true,
            params.flip,
            params.lifted,
            params.height_mesh,
        ));
    }
    Ok(out)
}

fn local_plane(
    plane: &ClippingPlane,
    matrix: &[[f64; 4]; 4],
) -> Result<([f64; 3], f32), SliceError> {
    let m = Transform3d::from_rows(*matrix);
    let inv = m
        .try_inverse_affine()
        .ok_or_else(|| SliceError::InvalidInput("singular section plane".into()))?;
    let inv_rows = *inv.as_matrix();
    let mut lin = [[0.0_f64; 4]; 4];
    for r in 0..3 {
        for c in 0..3 {
            lin[r][c] = inv_rows[r][c];
        }
    }
    lin[3][3] = 1.0;
    let a_inv = Transform3d::from_rows(lin)
        .try_inverse_affine()
        .ok_or_else(|| SliceError::InvalidInput("singular section plane".into()))?;
    let ar = *a_inv.as_matrix();
    let n = plane.normal();
    let raw = [
        ar[0][0] * n[0] + ar[1][0] * n[1] + ar[2][0] * n[2],
        ar[0][1] * n[0] + ar[1][1] * n[1] + ar[2][1] * n[2],
        ar[0][2] * n[0] + ar[1][2] * n[1] + ar[2][2] * n[2],
    ];
    let len = norm3(raw);
    if len == 0.0 || !len.is_finite() {
        return Err(SliceError::InvalidInput("singular section plane".into()));
    }
    let up = normalized3(raw);
    let mut offset = -plane.offset() / len;
    let t = [inv_rows[0][3], inv_rows[1][3], inv_rows[2][3]];
    offset -= up[0] * t[0] + up[1] * t[1] + up[2] * t[2];
    Ok((up, (-offset) as f32))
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
    let normal_new = normalized3([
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
        let _ = (offset, height_mesh);
        if dot * plane.offset() > limiting.offset() {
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
    let size = ((max_coord - (e * a).abs().max((e * b).abs()) / factor) / 4.0) as i64;
    let mut pg = Polygon::new(vec![
        Point::new(-size, 0),
        Point::new(size, 0),
        Point::new(size, 2 * size),
        Point::new(-size, 2 * size),
    ]);
    pg.rotate(angle.cos(), angle.sin());
    let tx = (-e * a / factor) as i64;
    let ty = (-e * b / factor) as i64;
    let points: Vec<Point> = pg
        .points()
        .iter()
        .map(|p| Point::new(p.x() + tx, p.y() + ty))
        .collect();
    let ep = vec![ExPolygon::new(Polygon::new(points), Vec::new())];
    difference_ex(&expolys, &ep)
        .map_err(|_| SliceError::InvalidInput("section polygon out of range".into()))
}

fn lift_matrix(m: &[[f64; 4]; 4], normal: [f64; 3], distance: f64) -> [[f64; 4]; 4] {
    let mut out = *m;
    for i in 0..3 {
        out[i][3] += normal[i] * distance;
    }
    out
}

#[cfg(test)]
mod tests;
