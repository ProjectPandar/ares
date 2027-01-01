//! Bed STL projection: `BedShapePanel::load_stl` (`BedShapeDialog.cpp:610-648`),
//! `TriangleMesh::horizontal_projection` (`TriangleMesh.cpp:430-433`) and
//! `project_mesh` (`TriangleMeshSlicer.cpp:2437-2460`).

use crate::geometry::{FillRule, union_ex, union_polygons_paths};
use crate::{geometry::CoordinateScale, mesh_slicer::slice_mesh_slabs};

use super::BedShapeFileError;

/// `project_mesh` + `horizontal_projection`: slice the mesh at -1e10/1e10,
/// union `top.front()` with `bottom.back()`, then union the result into
/// `ExPolygons`.
fn horizontal_projection(
    vertices: &[[f32; 3]],
    triangles: &[[u32; 3]],
) -> Result<Vec<crate::geometry::ExPolygon>, BedShapeFileError> {
    let zs = [-1.0e10_f32, 1.0e10_f32];
    let factor = 1.0 / CoordinateScale::Normal.factor();
    let scaled: Vec<[f32; 3]> = vertices
        .iter()
        .map(|vertex| {
            [
                vertex[0] * factor as f32,
                vertex[1] * factor as f32,
                vertex[2],
            ]
        })
        .collect();
    let mut projected = slice_mesh_slabs(&scaled, triangles, &zs, false, (true, true, false))
        .map_err(|_| BedShapeFileError::InvalidModel)?;
    let mut polygons = projected
        .top
        .first_mut()
        .map(std::mem::take)
        .unwrap_or_default();
    if let Some(bottom) = projected.bottom.last_mut() {
        polygons.append(bottom);
    }
    let unioned = union_polygons_paths(&polygons).map_err(|_| BedShapeFileError::InvalidModel)?;
    union_ex(&unioned, FillRule::NonZero).map_err(|_| BedShapeFileError::InvalidModel)
}

/// Loads an STL and returns its single CCW horizontal-projection contour in
/// millimetres. Error mapping matches `BedShapePanel::load_stl`.
pub fn bed_stl_contour(bytes: &[u8]) -> Result<Vec<[f64; 2]>, BedShapeFileError> {
    let loaded = crate::stl::load(bytes).map_err(|_| BedShapeFileError::InvalidModel)?;
    if loaded.triangles.is_empty() || loaded.vertices.is_empty() {
        return Err(BedShapeFileError::InvalidModel);
    }
    let raw_vertices = crate::project::raw_stl_mesh_vertices(&loaded.vertices);
    let expolygons = horizontal_projection(&raw_vertices, &loaded.triangles)?;
    if expolygons.is_empty() {
        return Err(BedShapeFileError::NoGeometry);
    }
    if expolygons.len() > 1 {
        return Err(BedShapeFileError::DisjointAreas);
    }
    let contour = expolygons[0].contour();
    let mut points = contour.points().to_vec();
    let mut polygon = crate::geometry::Polygon::new(std::mem::take(&mut points));
    if !polygon.is_counter_clockwise() {
        polygon.reverse();
    }
    let scale = CoordinateScale::Normal;
    Ok(polygon
        .points()
        .iter()
        .map(|point| [scale.unscale(point.x()), scale.unscale(point.y())])
        .collect())
}

/// `BedShapePanel::load_texture` / `load_model` suffix test
/// (`BedShapeDialog.cpp:651-686`): ASCII case-insensitive suffix.
pub fn bed_texture_suffix_valid(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".png") || lower.ends_with(".svg")
}

pub fn bed_model_suffix_valid(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".stl")
}

/// `STL_SVG_MAX_FILE_SIZE_MB` (`FileHelp.hpp:5`) and `is_file_too_large`
/// (`FileHelp.cpp:12-25`), shared with Create Printer / preset bundles.
pub const BED_FILE_MAX_SIZE_MB: u32 = 3;
pub const BED_FILE_MAX_BYTES: usize = BED_FILE_MAX_SIZE_MB as usize * 1024 * 1024;

pub fn bed_file_too_large(bytes: usize) -> bool {
    bytes > BED_FILE_MAX_BYTES
}

pub fn bed_file_size_message() -> String {
    format!("The file exceeds {BED_FILE_MAX_SIZE_MB} MB, please import again.")
}
