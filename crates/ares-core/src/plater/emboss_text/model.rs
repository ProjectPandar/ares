//! Text volume settings and mesh/JSON helper types for `plater::emboss_text`.

use crate::emboss::{
    EmbossFont, EmbossMesh, EmbossTextShape, HorizontalAlign as EmbossHorizontalAlign, SurfacePart,
    TextMeshOptions, TextShapeOptions, VerticalAlign as EmbossVerticalAlign, per_glyph_mesh,
    shape_to_mesh, text_shape,
};
use crate::project::{
    EmbossShape, EmbossStyle, EmbossStyleType, FontProp, HorizontalAlign, ProjectMesh,
    ProjectVolumeType, TextConfiguration, VerticalAlign,
};
use crate::{Point3d, SliceError, Transform3d};

/// Text configuration, style fields and depth to create or edit a text volume.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TextVolumeSettings {
    pub text: String,
    pub style: EmbossStyle,
    pub depth: f64,
    #[serde(rename = "fromSurface", default)]
    pub from_surface: Option<f32>,
}

impl TextVolumeSettings {
    pub fn new(text: impl Into<String>, style: EmbossStyle, depth: f64) -> Self {
        Self {
            text: text.into(),
            style,
            depth,
            from_surface: None,
        }
    }

    /// A file-descriptor style with `height` and the default depth (1 mm).
    pub fn file_font(text: impl Into<String>, font_path: impl Into<String>, height: f32) -> Self {
        Self {
            text: text.into(),
            style: EmbossStyle {
                name: String::new(),
                path: font_path.into(),
                kind: EmbossStyleType::FilePath,
                prop: FontProp {
                    size_in_mm: height,
                    ..FontProp::default()
                },
            },
            depth: 1.0,
            from_surface: None,
        }
    }
}

/// `is_text_empty` (`GLGizmoEmboss.cpp:1439-1440`): empty or only space/newline/tab/CR.
pub fn is_text_empty(text: &str) -> bool {
    text.is_empty()
        || text
            .chars()
            .all(|ch| matches!(ch, ' ' | '\n' | '\t' | '\r'))
}

pub(super) fn emboss_error(error: crate::emboss::EmbossError) -> SliceError {
    use crate::emboss::EmbossError;
    match error {
        EmbossError::InvalidFont(message) => SliceError::InvalidInput(message),
        EmbossError::InvalidInput(message) => SliceError::InvalidInput(message),
    }
}

pub(super) struct TextMesh {
    pub(super) shape: EmbossTextShape,
    pub(super) mesh: EmbossMesh,
}

pub(super) fn mesh_from_text(
    font: &mut EmbossFont,
    settings: &TextVolumeSettings,
    volume_type: ProjectVolumeType,
    parts: &[SurfacePart],
    text_transform: Option<Transform3d>,
) -> Result<TextMesh, SliceError> {
    let prop = &settings.style.prop;
    if !settings.depth.is_finite() || settings.depth <= 0.0 {
        return Err(SliceError::InvalidInput(
            "text depth must be positive".into(),
        ));
    }
    if !prop.size_in_mm.is_finite() || prop.size_in_mm <= 0.0 {
        return Err(SliceError::InvalidInput(
            "text height must be positive".into(),
        ));
    }
    let horizontal = match prop.align.0 {
        HorizontalAlign::Left => EmbossHorizontalAlign::Left,
        HorizontalAlign::Center | HorizontalAlign::Undefined => EmbossHorizontalAlign::Center,
        HorizontalAlign::Right => EmbossHorizontalAlign::Right,
    };
    let vertical = match prop.align.1 {
        VerticalAlign::Top => EmbossVerticalAlign::Top,
        VerticalAlign::Center | VerticalAlign::Undefined => EmbossVerticalAlign::Center,
        VerticalAlign::Bottom => EmbossVerticalAlign::Bottom,
    };
    let shape_options = TextShapeOptions {
        height: prop.size_in_mm,
        char_gap: prop.char_gap,
        line_gap: prop.line_gap,
        boldness: prop.boldness,
        skew: prop.skew,
        collection: prop.collection_number.unwrap_or(0),
        horizontal,
        vertical,
    };
    let options = TextMeshOptions {
        shape: shape_options,
        depth: settings.depth,
        is_outside: volume_type == ProjectVolumeType::ModelPart,
        from_surface: settings.from_surface,
    };
    let shape = text_shape(&settings.text, font, &options.shape).map_err(emboss_error)?;
    let mesh = if prop.per_glyph && !parts.is_empty() {
        let transform = text_transform.ok_or_else(|| {
            SliceError::InvalidInput("per-glyph projection needs a volume transform".into())
        })?;
        let mut projected = per_glyph_mesh(&settings.text, font, &options, parts, transform)
            .map_err(emboss_error)?;
        if projected.vertices.is_empty() {
            projected = shape_to_mesh(&shape, &options).map_err(emboss_error)?;
        }
        projected
    } else {
        shape_to_mesh(&shape, &options).map_err(emboss_error)?
    };
    if mesh.vertices.is_empty() || mesh.indices.is_empty() {
        return Err(SliceError::InvalidInput(
            "the text shape is empty; change text or font".into(),
        ));
    }
    Ok(TextMesh { shape, mesh })
}

pub(super) fn volume_name(text: &str) -> String {
    text.replace('\n', " ")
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

pub(super) fn style_shape(settings: &TextVolumeSettings, shape: &EmbossTextShape) -> EmbossShape {
    EmbossShape {
        scale: shape.scale,
        is_healed: shape.is_healed,
        depth: settings.depth,
        use_surface: false,
        fix_3mf_tr: None,
        svg_file: None,
    }
}

pub(super) fn text_configuration(settings: &TextVolumeSettings) -> TextConfiguration {
    TextConfiguration {
        style: settings.style.clone(),
        text: settings.text.clone(),
    }
}
