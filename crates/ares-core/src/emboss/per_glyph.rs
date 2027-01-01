//! Per-glyph text projection on section contours (`TextLines.cpp:154-325`,
//! `EmbossJob.cpp:841-955`, `Emboss.cpp:1963-2030`) and `from_surface`.

mod lines;
mod sample;

use std::f64::consts::PI;

use crate::Transform3d;
use crate::arrangement::SCALING_FACTOR;
use crate::plater::eigen::{scale_transform, translation_transform};

use super::mesh::{Projection, polygons2model};
use super::{EmbossError, EmbossFont, EmbossMesh, TextMeshOptions, shape};

const SAFE_SURFACE_OFFSET: f32 = 0.015;
const EM_2_MM: f64 = 5.0;

/// One solid part of the object sliced through each text line (`ModelVolume` in `TextLines.cpp:276`).
#[derive(Clone, Debug, PartialEq)]
pub struct SurfacePart {
    pub vertices: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
    pub transform: Transform3d,
}

fn rotation_y(angle: f64) -> Transform3d {
    let (sin, cos) = angle.sin_cos();
    Transform3d::from_rows([
        [cos, 0.0, sin, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [-sin, 0.0, cos, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ])
}

/// Projects text glyphs along section contours of the object's solid parts
/// (`EmbossJob.cpp:866-955`). `from_surface` shifts every glyph along its local Z.
pub fn per_glyph_mesh(
    text: &str,
    font: &mut EmbossFont,
    options: &TextMeshOptions,
    parts: &[SurfacePart],
    text_transform: Transform3d,
) -> Result<EmbossMesh, EmbossError> {
    if options.depth <= 0.0 {
        return Err(EmbossError::InvalidInput(
            "text depth must be positive".into(),
        ));
    }
    let shape = shape::text_shape(text, font, &options.shape)?;
    let centers = lines::line_centers(text, font, options, &shape)?;
    let lines = lines::text_lines(parts, text_transform, &centers)?;
    let bounds = lines::create_line_bounds(&shape.glyphs, lines.len());
    let em_2_polygon = (EM_2_MM / SCALING_FACTOR).round() as i64;
    let depth_lattice = options.depth / shape.scale;
    let mut mesh = EmbossMesh {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    let mut shape_offset = 0usize;
    for (line_index, line) in lines.iter().enumerate() {
        let line_bounds = &bounds[line_index];
        let samples = sample::sample_slice(line, line_bounds, shape.scale);
        let angles: Vec<f64> = samples
            .iter()
            .map(|sample| sample::calculate_angle(em_2_polygon, sample, &line.polygon))
            .collect();
        for (index, glyph_bounds) in line_bounds.iter().enumerate() {
            let Some(glyph_bounds) = glyph_bounds else {
                continue;
            };
            let center = glyph_bounds.center();
            let to_zero_x = center.x() as f64 * shape.scale;
            let mut surface_offset = if options.is_outside {
                -SAFE_SURFACE_OFFSET
            } else {
                -options.depth as f32 + SAFE_SURFACE_OFFSET
            };
            if let Some(from_surface) = options.from_surface {
                surface_offset += from_surface;
            }
            let sample = &samples[index];
            let offset_x = sample.point.x() as f64 * SCALING_FACTOR;
            let offset_y = sample.point.y() as f64 * SCALING_FACTOR;
            let transform = translation_transform([offset_x, 0.0, -offset_y])
                .then(rotation_y(angles[index] + PI / 2.0))
                .then(translation_transform([
                    -to_zero_x,
                    0.0,
                    f64::from(surface_offset),
                ]))
                .then(scale_transform([shape.scale; 3]));
            let glyph = &shape.glyphs[shape_offset + index];
            let projection = Projection::Transform {
                transform,
                depth: depth_lattice,
            };
            let glyph_mesh = polygons2model(&glyph.expolygons, &projection)?;
            let base = mesh.vertices.len() as u32;
            mesh.vertices.extend(glyph_mesh.vertices);
            mesh.indices.extend(
                glyph_mesh
                    .indices
                    .into_iter()
                    .map(|triangle| triangle.map(|vertex| vertex + base)),
            );
        }
        shape_offset += line_bounds.len();
    }
    Ok(mesh)
}
