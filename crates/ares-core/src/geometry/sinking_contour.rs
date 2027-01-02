//! `GLVolume::SinkingContours::update` (`3DScene.cpp:130-185`): the white band at the bed plane.

use super::{
    CoordinateScale, JoinType, difference_polygons_ex, offset_paths, triangulate_expolygon_3d,
    union_polygons_paths,
};
use crate::mesh_slicer::{
    chain_lines_by_triangle_connectivity, coplanar_edges, index_mesh_edges, make_loops,
    slice_mesh_on_planes,
};
use crate::{CancelToken, Point3d, SliceError, Transform3d};

/// The triangles of the sinking contour for `vertices`/`triangles` under the explicit
/// world matrix: slice at z = 0 (`slice_mesh`), union the plain polygons, then the ring
/// between +0.25 mm and -0.25 mm Miter offsets and `diff_ex`, triangulated at z = 0.015.
/// The caller checks `is_sinking() && !is_below_printbed()` before calling this.
pub fn sinking_contour_band(
    vertices: &[[f32; 3]],
    triangles: &[[u32; 3]],
    world: Transform3d,
) -> Result<Vec<[f32; 3]>, SliceError> {
    if triangles.is_empty() {
        return Ok(Vec::new());
    }
    let scale = CoordinateScale::Normal;
    let cancel = CancelToken::new();
    let slicing_transform = world.prescaled_xy(scale.factor());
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
            let p = world.transform_point(Point3d::new(
                f64::from(vertex[0]),
                f64::from(vertex[1]),
                f64::from(vertex[2]),
            ));
            [p.x, p.y, p.z]
        })
        .collect::<Vec<_>>();
    let coplanar = coplanar_edges(&plane_vertices, triangles, &topology, scale.factor());
    let layers = slice_mesh_on_planes(&scaled_vertices, triangles, &[0.0], &topology, &cancel)?;
    let Some(lines) = layers.into_iter().next() else {
        return Ok(Vec::new());
    };
    let max_gap = scale
        .checked_scale(2.0)
        .ok_or_else(|| SliceError::InvalidInput("2 mm loop gap is outside the scale".to_owned()))?;
    let loops = make_loops(
        chain_lines_by_triangle_connectivity(lines, &coplanar),
        max_gap,
    );
    let polygons = union_polygons_paths(loops.polygons()).map_err(band_error)?;
    if polygons.is_empty() {
        return Ok(Vec::new());
    }
    let delta = scale.scaled_delta(0.25) as f32;
    let expanded = offset_paths(&polygons, delta, JoinType::Miter, 3.0).map_err(band_error)?;
    let shrunk = offset_paths(&polygons, -delta, JoinType::Miter, 3.0).map_err(band_error)?;
    let band = difference_polygons_ex(&expanded, &shrunk).map_err(band_error)?;
    let mut triangles = Vec::new();
    for region in band {
        for point in triangulate_expolygon_3d(&region, 0.0, false, scale) {
            triangles.push([
                point[0] as f32,
                point[1] as f32,
                point[2] as f32 + 0.015_f32,
            ]);
        }
    }
    Ok(triangles)
}

fn band_error<T>(_: T) -> SliceError {
    SliceError::InvalidInput(
        "sinking contour geometry is outside the supported Clipper range".into(),
    )
}
