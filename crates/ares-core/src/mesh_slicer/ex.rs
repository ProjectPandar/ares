//! `slice_mesh_ex` (`TriangleMeshSlicer.cpp:2142-2195`): slice on planes
//! through the mesh, transform on the fly without flipping mirrored
//! triangles, chain loops and union them into ExPolygons with holes.

use super::{
    chain_lines_by_triangle_connectivity, coplanar_edges, index_mesh_edges, make_loops,
    slice_mesh_on_planes,
};
use crate::{
    CancelToken, Point3d, SliceError, Transform3d,
    geometry::{CoordinateScale, ExPolygon, FillRule, union_ex},
};

pub(crate) fn slice_mesh_ex(
    (vertices, triangles): (&[[f32; 3]], &[[u32; 3]]),
    planes: &[f32],
    (transform, scale): (Transform3d, CoordinateScale),
    cancel: &CancelToken,
) -> Result<Vec<Vec<ExPolygon>>, SliceError> {
    if triangles.is_empty() {
        return Ok(vec![Vec::new(); planes.len()]);
    }
    let slicing_transform = transform.prescaled_xy(scale.factor());
    let scaled_vertices = vertices
        .iter()
        .map(|vertex| {
            let transformed = slicing_transform.transform_point_f32(Point3d::new(
                f64::from(vertex[0]),
                f64::from(vertex[1]),
                f64::from(vertex[2]),
            ));
            let xy_valid = transformed[..2]
                .iter()
                .all(|value| (i64::MIN as f64..-(i64::MIN as f64)).contains(&f64::from(*value)));
            if xy_valid && transformed[2].is_finite() {
                Ok(transformed)
            } else {
                Err(SliceError::InvalidInput(
                    "mesh slicing coordinate is nonfinite or outside the scaled coordinate range"
                        .to_owned(),
                ))
            }
        })
        .collect::<Result<Vec<_>, SliceError>>()?;
    let topology = index_mesh_edges(triangles)?;
    let plane_vertices = vertices
        .iter()
        .map(|vertex| {
            let p = transform.transform_point(Point3d::new(
                f64::from(vertex[0]),
                f64::from(vertex[1]),
                f64::from(vertex[2]),
            ));
            [p.x, p.y, p.z]
        })
        .collect::<Vec<_>>();
    let coplanar = coplanar_edges(&plane_vertices, triangles, &topology, scale.factor());
    let layers = slice_mesh_on_planes(&scaled_vertices, triangles, planes, &topology, cancel)?;
    let max_gap = scale
        .checked_scale(2.0)
        .ok_or_else(|| SliceError::InvalidInput("2 mm loop gap is outside the scale".to_owned()))?;
    let mut out = Vec::with_capacity(layers.len());
    for lines in layers {
        let loops = make_loops(
            chain_lines_by_triangle_connectivity(lines, &coplanar),
            max_gap,
        );
        out.push(union_ex(loops.polygons(), FillRule::NonZero).map_err(|_| {
            SliceError::InvalidInput(
                "mesh slicing loop union is outside the supported Clipper range".to_owned(),
            )
        })?);
    }
    Ok(out)
}
