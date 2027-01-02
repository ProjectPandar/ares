//! SVG emboss settings and mesh helpers for `plater::emboss_svg`.

use serde::{Deserialize, Serialize};

use crate::emboss::svg::{EmbossSvgShape, create_shape_warnings, svg_shape, svg_to_mesh};
use crate::emboss::{EmbossError, EmbossMesh, TextMeshOptions};
use crate::project::{EmbossShape, ProjectMesh, ProjectVolumeType, SvgFile};
use crate::{Point3d, SliceError};

/// Settings and read-only state of one SVG volume for the SVG window.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SvgVolumeSettings {
    pub depth: f64,
    pub width: f64,
    pub height: f64,
    pub scale_x: f64,
    pub scale_y: f64,
    pub path: String,
    pub path_in_3mf: String,
    pub warnings: Vec<String>,
    pub shape_points: usize,
    #[serde(default)]
    pub from_surface: Option<f32>,
}

/// One SVG edit: depth and optional absolute width/height (the window sends the changed axes).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SvgVolumeUpdate {
    pub depth: f64,
    pub width: Option<f64>,
    pub height: Option<f64>,
}

/// One SVG source: raw file bytes and the name or path they were loaded from.
#[derive(Clone, Copy, Debug)]
pub struct SvgSource<'a> {
    pub data: &'a [u8],
    pub path: &'a str,
}

impl<'a> SvgSource<'a> {
    pub fn new(data: &'a [u8], path: &'a str) -> Self {
        Self { data, path }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SvgMirrorAxis {
    X,
    Y,
}

pub(super) fn emboss_error(error: EmbossError) -> SliceError {
    match error {
        EmbossError::InvalidFont(message) => SliceError::InvalidInput(message),
        EmbossError::InvalidInput(message) => SliceError::InvalidInput(message),
    }
}

/// `select_shape` validation (`GLGizmoSVG.cpp:2263-2289`): `.svg` suffix and at least one path.
pub(super) fn parse_svg_data(
    data: &[u8],
    path: &str,
    tolerance_scale: f64,
) -> Result<EmbossSvgShape, SliceError> {
    if path.is_empty() || !path.to_ascii_lowercase().ends_with(".svg") {
        return Err(SliceError::InvalidInput(format!(
            "Filename has to end with \".svg\" but you selected {path}"
        )));
    }
    let shape = parse_svg_contents(data, tolerance_scale)?;
    if shape.shapes_with_ids.is_empty() {
        return Err(SliceError::InvalidInput(format!(
            "SVG file does NOT contain a single path to be embossed ({path})."
        )));
    }
    Ok(shape)
}

/// Parses stored bytes without a path check (used after `Forget the file path`).
pub(super) fn parse_svg_contents(
    data: &[u8],
    tolerance_scale: f64,
) -> Result<EmbossSvgShape, SliceError> {
    let text = String::from_utf8_lossy(data);
    svg_shape(&text, tolerance_scale).map_err(emboss_error)
}

pub(super) fn svg_mesh(
    shape: &EmbossSvgShape,
    depth: f64,
    volume_type: ProjectVolumeType,
) -> Result<EmbossMesh, SliceError> {
    if !depth.is_finite() || depth <= 0.0 {
        return Err(SliceError::InvalidInput(
            "SVG depth must be positive".into(),
        ));
    }
    let options = TextMeshOptions {
        depth,
        is_outside: volume_type == ProjectVolumeType::ModelPart,
        from_surface: None,
        ..Default::default()
    };
    let mesh = svg_to_mesh(shape, &options).map_err(emboss_error)?;
    if mesh.vertices.is_empty() || mesh.indices.is_empty() {
        return Err(SliceError::InvalidInput(
            "the SVG shape is empty; choose another file".into(),
        ));
    }
    Ok(mesh)
}

pub(super) fn project_mesh(mesh: &EmbossMesh) -> ProjectMesh {
    ProjectMesh::new(
        mesh.vertices
            .iter()
            .map(|vertex| {
                Point3d::new(
                    f64::from(vertex[0]),
                    f64::from(vertex[1]),
                    f64::from(vertex[2]),
                )
            })
            .collect(),
        mesh.indices.clone(),
        Vec::new(),
    )
}

pub(super) fn mesh_bounds(mesh: &EmbossMesh) -> (Point3d, Point3d) {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for vertex in &mesh.vertices {
        for axis in 0..3 {
            let value = f64::from(vertex[axis]);
            min[axis] = min[axis].min(value);
            max[axis] = max[axis].max(value);
        }
    }
    (
        Point3d::new(min[0], min[1], min[2]),
        Point3d::new(max[0], max[1], max[2]),
    )
}

/// `get_file_name` (`GLGizmoSVG.cpp:2118-2141`): basename without the last extension.
pub(super) fn file_stem(path: &str) -> &str {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    match name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem,
        _ => name,
    }
}

/// `volume_name` (`GLGizmoSVG.cpp:2143-2149`): file name without extension, else `SVG shape`.
pub(super) fn volume_name(path: &str) -> String {
    let stem = file_stem(path);
    if stem.is_empty() || stem == path && !path.contains('.') {
        "SVG shape".to_owned()
    } else {
        stem.to_owned()
    }
}

pub(super) fn svg_file(path: &str, path_in_3mf: String, data: &[u8]) -> SvgFile {
    SvgFile {
        path: path.to_owned(),
        path_in_3mf,
        file_data: Some(data.to_vec()),
    }
}

pub(super) fn emboss_shape(shape: &EmbossSvgShape, depth: f64, svg: SvgFile) -> EmbossShape {
    EmbossShape {
        scale: shape.scale,
        is_healed: shape.is_healed,
        depth,
        use_surface: false,
        fix_3mf_tr: None,
        svg_file: Some(svg),
    }
}

/// Bounding box size in millimetres before the volume scale, plus point count for the Size tooltip.
pub(super) fn shape_size(shape: &EmbossSvgShape) -> (f64, f64, usize) {
    let mut min = [i64::MAX; 2];
    let mut max = [i64::MIN; 2];
    let mut points = 0usize;
    for glyph in &shape.shapes_with_ids {
        for expolygon in &glyph.expolygons {
            let polygons = std::iter::once(expolygon.contour()).chain(expolygon.holes());
            for point in polygons.flat_map(|polygon| polygon.points()) {
                points += 1;
                min[0] = min[0].min(point.x());
                min[1] = min[1].min(point.y());
                max[0] = max[0].max(point.x());
                max[1] = max[1].max(point.y());
            }
        }
    }
    if points == 0 {
        return (0.0, 0.0, 0);
    }
    let width = (max[0] - min[0]) as f64 * shape.scale;
    let height = (max[1] - min[1]) as f64 * shape.scale;
    (width, height, points)
}

pub(super) fn warnings(shape: &EmbossSvgShape, scale: f64) -> Vec<String> {
    create_shape_warnings(shape, scale as f32)
}
