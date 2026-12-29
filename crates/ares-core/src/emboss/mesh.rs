//! Flat orthographic emboss mesh (`Emboss.cpp:1592-1728`, `EmbossJob.cpp:958-980`).

use super::{EmbossError, EmbossTextShape, TextMeshOptions};
use crate::geometry::Point;

#[derive(Clone, Debug, PartialEq)]
pub struct EmbossMesh {
    pub vertices: Vec<[f32; 3]>,
    pub indices: Vec<[u32; 3]>,
}

fn add_quad(i1: u32, i2: u32, count_point: u32, indices: &mut Vec<[u32; 3]>) {
    let i1_back = i1 + count_point;
    let i2_back = i2 + count_point;
    indices.push([i2, i2_back, i1]);
    indices.push([i1_back, i1, i2_back]);
}

pub(crate) fn orthographic_mesh(
    shape: &EmbossTextShape,
    options: &TextMeshOptions,
) -> Result<EmbossMesh, EmbossError> {
    if shape.final_expolygons.is_empty() {
        return Ok(EmbossMesh {
            vertices: Vec::new(),
            indices: Vec::new(),
        });
    }
    let mut points: Vec<Point> = Vec::new();
    let mut polygon_sizes: Vec<usize> = Vec::new();
    for expolygon in &shape.final_expolygons {
        for polygon in std::iter::once(expolygon.contour()).chain(expolygon.holes()) {
            points.extend_from_slice(polygon.points());
            polygon_sizes.push(polygon.points().len());
        }
    }
    let mut rings = Vec::with_capacity(polygon_sizes.len());
    let mut offset = 0usize;
    for &size in &polygon_sizes {
        rings.push(offset..offset + size);
        offset += size;
    }
    let coordinates: Vec<[f64; 2]> = points
        .iter()
        .map(|point| [point.x() as f64, point.y() as f64])
        .collect();
    let shape_triangles =
        crate::project::export_stl::repair::cdt::triangulate(&coordinates, &rings)
            .ok_or_else(|| EmbossError::InvalidInput("triangulation failed".into()))?;
    let shape_triangles: Vec<[u32; 3]> = shape_triangles
        .into_iter()
        .map(|triangle| [triangle[0] as u32, triangle[1] as u32, triangle[2] as u32])
        .collect();
    let scale = shape.scale;
    let depth = options.depth;
    let offset = if options.is_outside {
        -0.015f32
    } else {
        0.015f32 - depth as f32
    } + options.from_surface.unwrap_or(0.0);
    let offset = f64::from(offset);
    let count_point = points.len() as u32;
    let mut vertices = Vec::with_capacity(points.len() * 2);
    let mut back = Vec::with_capacity(points.len());
    for point in &points {
        let x = point.x() as f64 * scale;
        let y = point.y() as f64 * scale;
        vertices.push([x as f32, y as f32, offset as f32]);
        back.push([x as f32, y as f32, (offset + depth) as f32]);
    }
    vertices.extend(back);
    let mut indices = Vec::with_capacity(shape_triangles.len() * 2 + points.len() * 2);
    for triangle in &shape_triangles {
        indices.push([triangle[0], triangle[2], triangle[1]]);
    }
    for triangle in &shape_triangles {
        indices.push([
            triangle[0] + count_point,
            triangle[1] + count_point,
            triangle[2] + count_point,
        ]);
    }
    let mut polygon_offset = 0u32;
    for size in polygon_sizes {
        let size = size as u32;
        let mut prev = polygon_offset + size - 1;
        for index in 0..size {
            let point = polygon_offset + index;
            add_quad(prev, point, count_point, &mut indices);
            prev = point;
        }
        polygon_offset += size;
    }
    Ok(EmbossMesh { vertices, indices })
}
