//! Height Range cursor (`TriangleSelector.cpp:1167-1197` at v2.5.5 `3c88cf76`): every facet
//! intersecting the world-Z slab `[z_world, z_world + height]` in one model part.

use super::brush::SelectionCursor;
use super::brush_geometry::transform_point;
use super::{Triangle, Vector};
use crate::Transform3d;

pub(crate) struct HeightRangeCursor {
    z_world: f32,
    height: f32,
    trafo: Transform3d,
    uniform_scaling: bool,
    radius_sqr: f32,
}

impl HeightRangeCursor {
    pub(crate) fn new(z_world: f32, height: f32, trafo: Transform3d) -> Self {
        let factors = crate::plater::transformation::scaling_factor(trafo);
        let uniform =
            (factors[0] - factors[1]).abs() < 1e-4 && (factors[1] - factors[2]).abs() < 1e-4;
        let radius_sqr = if uniform {
            let quotient = 1.0 / factors[0];
            (quotient * quotient) as f32
        } else {
            1.0
        };
        Self {
            z_world,
            height,
            trafo,
            uniform_scaling: uniform,
            radius_sqr,
        }
    }
}

impl SelectionCursor for HeightRangeCursor {
    fn radius_sqr(&self) -> f32 {
        self.radius_sqr
    }

    fn is_height_range(&self) -> bool {
        true
    }

    fn world_point(&self, point: Vector) -> Vector {
        if self.uniform_scaling {
            point
        } else {
            transform_point(self.trafo, point)
        }
    }

    fn vertices_inside(&self, vertices: &[Vector], triangle: Triangle) -> usize {
        let bot_z = self.z_world - 0.02;
        let top_z = self.z_world + self.height + 0.02;
        triangle
            .vertices
            .iter()
            .filter(|&&index| {
                let z = transform_point(self.trafo, vertices[index as usize])[2];
                z > bot_z && z < top_z
            })
            .count()
    }

    fn is_pointer_in_triangle(&self, _vertices: &[Vector], _triangle: Triangle) -> bool {
        false
    }

    fn is_edge_inside_cursor(&self, vertices: &[Vector], triangle: Triangle) -> bool {
        let top_z = (f64::from(self.z_world + self.height) + 1e-4) as f32;
        let bot_z = (f64::from(self.z_world) - 1e-4) as f32;
        let z = triangle
            .vertices
            .map(|index| transform_point(self.trafo, vertices[index as usize])[2]);
        !((z[0] < bot_z && z[1] < bot_z && z[2] < bot_z)
            || (z[0] > top_z && z[1] > top_z && z[2] > top_z))
    }

    fn is_facet_visible(&self, _face_normals: &[Vector], _facet: usize) -> bool {
        true
    }
}
