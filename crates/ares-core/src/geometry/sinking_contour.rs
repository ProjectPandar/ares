//! `GLVolume::SinkingContours::update` (`3DScene.cpp:130-185`): the white band at the bed plane.

use super::{
    CoordinateScale, JoinType, difference_ex, offset_expolygons, triangulate_expolygon_3d,
};
use crate::mesh_slicer::slice_mesh_ex;
use crate::{CancelToken, ProjectMesh, SliceError, Transform3d};

/// The triangles of the sinking contour for `mesh` under the explicit world matrix:
/// cut at z = 0, union, then the ring between +0.25 mm and -0.25 mm Miter offsets at z = 0.015.
pub fn sinking_contour_band(
    mesh: &ProjectMesh,
    world: Transform3d,
) -> Result<Vec<[f32; 3]>, SliceError> {
    let vertices: Vec<[f32; 3]> = mesh
        .vertices()
        .iter()
        .map(|point| [point.x as f32, point.y as f32, point.z as f32])
        .collect();
    let layers = slice_mesh_ex(
        (&vertices, mesh.triangles()),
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

#[cfg(test)]
mod tests {
    use super::sinking_contour_band;
    use crate::{Point3d, ProjectMesh, Transform3d};

    fn cube() -> ProjectMesh {
        let mut vertices = Vec::new();
        for &z in &[0.0_f64, 10.0] {
            for &(x, y) in &[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)] {
                vertices.push(Point3d::new(x, y, z));
            }
        }
        let triangles = vec![
            [0, 2, 1],
            [0, 3, 2],
            [4, 5, 6],
            [4, 6, 7],
            [0, 1, 5],
            [0, 5, 4],
            [1, 2, 6],
            [1, 6, 5],
            [2, 3, 7],
            [2, 7, 6],
            [3, 0, 4],
            [3, 4, 7],
        ];
        ProjectMesh::new(vertices, triangles, Vec::new())
    }

    fn translated(dz: f64) -> Transform3d {
        Transform3d::from_column_major([
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, dz, 1.0,
        ])
    }

    #[test]
    fn cube_sunk_two_millimetres_has_the_ring_at_z_0015() {
        let triangles = sinking_contour_band(&cube(), translated(-2.0)).unwrap();
        assert!(!triangles.is_empty());
        assert!(triangles.iter().all(|p| (p[2] - 0.015).abs() < 1e-5));
        let xs: Vec<f32> = triangles.iter().map(|p| p[0]).collect();
        assert!((xs.iter().cloned().fold(f32::MAX, f32::min) + 0.25).abs() < 1e-4);
        assert!((xs.iter().cloned().fold(f32::MIN, f32::max) - 10.25).abs() < 1e-4);
    }

    #[test]
    fn cube_that_only_touches_or_is_below_the_bed_has_no_contour() {
        assert!(
            sinking_contour_band(&cube(), transformed_identity())
                .unwrap()
                .is_empty()
        );
        assert!(
            sinking_contour_band(&cube(), translated(-10.0))
                .unwrap()
                .is_empty()
        );
    }

    fn transformed_identity() -> Transform3d {
        Transform3d::IDENTITY
    }
}
