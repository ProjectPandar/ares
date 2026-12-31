//! `GLVolume::SinkingContours::update` (`3DScene.cpp:130-185`): the white band at the bed plane.

use super::{
    CoordinateScale, JoinType, difference_ex, offset_expolygons, triangulate_expolygon_3d,
};
use crate::mesh_slicer::slice_mesh_ex;
use crate::{CancelToken, SliceError, Transform3d};

/// The triangles of the sinking contour for `mesh` under the explicit world matrix:
/// cut at z = 0, union, then the ring between +0.25 mm and -0.25 mm Miter offsets at z = 0.015.
pub fn sinking_contour_band(
    vertices: &[[f32; 3]],
    triangles: &[[u32; 3]],
    world: Transform3d,
) -> Result<Vec<[f32; 3]>, SliceError> {
    let layers = slice_mesh_ex(
        (vertices, triangles),
        &[0.0],
        (world, CoordinateScale::Normal),
        &CancelToken::new(),
    )?;
    let Some(slices) = layers.into_iter().next() else {
        return Ok(Vec::new());
    };
    if slices.is_empty() {
        return Ok(Vec::new());
    }
    let delta = CoordinateScale::Normal.scaled_delta(0.25) as f32;
    let expanded = offset_expolygons(&slices, delta, JoinType::Miter, 3.0).map_err(band_error)?;
    let shrunk = offset_expolygons(&slices, -delta, JoinType::Miter, 3.0).map_err(band_error)?;
    let band = difference_ex(&expanded, &shrunk).map_err(band_error)?;
    let mut triangles = Vec::new();
    for region in band {
        triangles.extend(
            triangulate_expolygon_3d(&region, 0.015, false, CoordinateScale::Normal)
                .into_iter()
                .map(|point| [point[0] as f32, point[1] as f32, point[2] as f32]),
        );
    }
    Ok(triangles)
}

fn band_error<T>(_: T) -> SliceError {
    SliceError::InvalidInput(
        "sinking contour geometry is outside the supported Clipper range".into(),
    )
}
