//! TriangleSelector.cpp brush cursors (v2.5.5 `3c88cf76`): Circle, Sphere and the
//! Capsule2D/Capsule3D drag cursors, with overhang normal transforms.

use super::brush_geometry::{
    add, float_inverse_transpose, is_circle_pointer_inside_triangle, test_line_inside_capsule,
    test_line_inside_sphere, transform_point,
};
use super::cursor::TriangleCursor;
use super::{Triangle, Vector, cross, dot, normalized, squared_norm, sub};
use crate::Transform3d;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum BrushKind {
    Circle,
    Sphere,
    Capsule2D,
    Capsule3D,
}

pub(crate) struct HeightRangeCursor {
    z_world: f32,
    height: f32,
    trafo: Transform3d,
    radius_sqr: f32,
}

impl HeightRangeCursor {
    pub(crate) fn new(z_world: f32, height: f32, trafo: Transform3d) -> Self {
        let factors = crate::plater::transformation::scaling_factor(trafo);
        let uniform =
            (factors[0] - factors[1]).abs() < 1e-4 && (factors[1] - factors[2]).abs() < 1e-4;
        let radius = if uniform {
            (1.0 / factors[0]) as f32
        } else {
            1.0
        };
        Self {
            z_world,
            height,
            trafo,
            radius_sqr: radius * radius,
        }
    }
}

impl SelectionCursor for HeightRangeCursor {
    fn radius_sqr(&self) -> f32 {
        self.radius_sqr
    }

    fn world_point(&self, point: Vector) -> Vector {
        point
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
        let top_z = self.z_world + self.height + 1e-4_f32;
        let bot_z = self.z_world - 1e-4_f32;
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

pub(crate) struct BrushCursor {
    kind: BrushKind,
    center: Vector,
    second_center: Vector,
    dir: Vector,
    radius: f32,
    radius_sqr: f32,
    uniform_scaling: bool,
    trafo: Transform3d,
    trafo_normal: [[f32; 3]; 3],
}

impl BrushCursor {
    pub(crate) fn single(
        kind: BrushKind,
        center: Vector,
        camera: Vector,
        radius_world: f32,
        trafo: Transform3d,
    ) -> Self {
        let factors = crate::plater::transformation::scaling_factor(trafo);
        let uniform =
            (factors[0] - factors[1]).abs() < 1e-4 && (factors[1] - factors[2]).abs() < 1e-4;
        let (source, radius, radius_sqr) = if uniform {
            let quotient = f64::from(radius_world) / factors[0];
            (camera, quotient as f32, (quotient * quotient) as f32)
        } else {
            (
                transform_point(trafo, camera),
                radius_world,
                radius_world * radius_world,
            )
        };
        let center = if uniform {
            center
        } else {
            transform_point(trafo, center)
        };
        let dir = normalized(sub(center, source));
        let trafo_normal = if uniform {
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
        } else {
            float_inverse_transpose(trafo)
        };
        Self {
            kind,
            center,
            second_center: center,
            dir,
            radius,
            radius_sqr,
            uniform_scaling: uniform,
            trafo,
            trafo_normal,
        }
    }

    pub(crate) fn double(
        kind: BrushKind,
        (first_center, second_center): (Vector, Vector),
        camera: Vector,
        radius_world: f32,
        trafo: Transform3d,
    ) -> Self {
        let factors = crate::plater::transformation::scaling_factor(trafo);
        let uniform =
            (factors[0] - factors[1]).abs() < 1e-4 && (factors[1] - factors[2]).abs() < 1e-4;
        let (source, radius, radius_sqr) = if uniform {
            let quotient = f64::from(radius_world) / factors[0];
            (camera, quotient as f32, (quotient * quotient) as f32)
        } else {
            (
                transform_point(trafo, camera),
                radius_world,
                radius_world * radius_world,
            )
        };
        let (first_center, second_center) = if uniform {
            (first_center, second_center)
        } else {
            (
                transform_point(trafo, first_center),
                transform_point(trafo, second_center),
            )
        };
        let dir = normalized(sub(first_center, source));
        let trafo_normal = if uniform {
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
        } else {
            float_inverse_transpose(trafo)
        };
        Self {
            kind,
            center: first_center,
            second_center,
            dir,
            radius,
            radius_sqr,
            uniform_scaling: uniform,
            trafo,
            trafo_normal,
        }
    }

    fn mesh_point(&self, point: Vector) -> Vector {
        if self.uniform_scaling {
            point
        } else {
            transform_point(self.trafo, point)
        }
    }

    fn inside_sphere(&self, point: Vector, center: Vector) -> bool {
        squared_norm(sub(center, point)) < self.radius_sqr
    }

    fn inside_capsule3d(&self, point: Vector) -> bool {
        let first_diff = sub(self.center, point);
        let second_diff = sub(self.second_center, point);
        if squared_norm(first_diff) < self.radius_sqr || squared_norm(second_diff) < self.radius_sqr
        {
            return true;
        }
        let centers_diff = sub(self.second_center, self.center);
        dot(first_diff, centers_diff) <= 0.0
            && dot(second_diff, centers_diff) >= 0.0
            && squared_norm(cross(first_diff, centers_diff)).sqrt()
                / squared_norm(centers_diff).sqrt()
                <= self.radius
    }

    fn inside_capsule2d(&self, point: Vector) -> bool {
        let first_diff = sub(self.center, point);
        let first_projected = sub(
            first_diff,
            super::scale(self.dir, dot(first_diff, self.dir)),
        );
        if squared_norm(first_projected) < self.radius_sqr {
            return true;
        }
        let second_diff = sub(self.second_center, point);
        let second_projected = sub(
            second_diff,
            super::scale(self.dir, dot(second_diff, self.dir)),
        );
        if squared_norm(second_projected) < self.radius_sqr {
            return true;
        }
        let centers_diff = sub(self.second_center, self.center);
        let centers_projected = sub(
            centers_diff,
            super::scale(self.dir, dot(centers_diff, self.dir)),
        );
        if dot(first_projected, centers_projected) <= 0.0
            && dot(second_projected, centers_projected) >= 0.0
        {
            let rectangle_dir = cross(centers_diff, self.dir);
            let offset = super::scale(normalized(rectangle_dir), self.radius);
            let rectangle_a = sub(self.center, offset);
            let rectangle_d = add(self.center, offset);
            if dot(sub(rectangle_a, point), rectangle_dir) <= 0.0
                && dot(sub(rectangle_d, point), rectangle_dir) >= 0.0
            {
                return true;
            }
        }
        false
    }

    fn edge_inside_sphere(&self, a: Vector, b: Vector) -> bool {
        test_line_inside_sphere(a, b, self.center, self.radius)
    }

    fn edge_inside_circle(&self, a: Vector, b: Vector) -> bool {
        let side = normalized(sub(b, a));
        let t = dot(sub(self.center, a), side);
        let vector = sub(add(a, super::scale(side, t)), self.center);
        let dist_sqr = squared_norm(vector) - dot(vector, self.dir).powi(2);
        dist_sqr < self.radius_sqr && t >= 0.0 && t <= squared_norm(sub(b, a)).sqrt()
    }

    fn edge_inside_capsule2d(&self, a: Vector, b: Vector) -> bool {
        let centers_diff = sub(self.second_center, self.center);
        let rectangle_dir = cross(centers_diff, self.dir);
        let offset = super::scale(normalized(rectangle_dir), self.radius);
        let rectangle_a = sub(self.center, offset);
        let rectangle_d = add(self.center, offset);
        let edge_inside_rectangle =
            |edge_a: Vector, edge_b: Vector, origin: Vector, normal: Vector| -> bool {
                let line_dir = sub(edge_b, edge_a);
                let denominator = dot(normal, line_dir);
                if denominator == 0.0 {
                    return false;
                }
                let plane_d = dot(normal, origin);
                let t = (plane_d - dot(normal, edge_a)) / denominator;
                if !(0.0..=1.0).contains(&t) {
                    return false;
                }
                let intersection = add(edge_a, super::scale(line_dir, t));
                dot(self.center, centers_diff) <= dot(intersection, centers_diff)
                    && dot(intersection, centers_diff) <= dot(self.second_center, centers_diff)
            };
        let edge_dir = sub(b, a);
        let edge_dir_n = normalized(edge_dir);
        let t1 = dot(sub(self.center, a), edge_dir_n);
        let t2 = dot(sub(self.second_center, a), edge_dir_n);
        let vector1 = sub(add(a, super::scale(edge_dir_n, t1)), self.center);
        let vector2 = sub(add(a, super::scale(edge_dir_n, t2)), self.second_center);
        let dist1 = squared_norm(vector1) - dot(vector1, self.dir).powi(2);
        if dist1 < self.radius_sqr && t1 >= 0.0 && t1 <= squared_norm(edge_dir).sqrt() {
            return true;
        }
        let dist2 = squared_norm(vector2) - dot(vector2, self.dir).powi(2);
        if dist2 < self.radius_sqr && t2 >= 0.0 && t2 <= squared_norm(edge_dir).sqrt() {
            return true;
        }
        edge_inside_rectangle(a, b, rectangle_a, sub(rectangle_d, rectangle_a))
            || edge_inside_rectangle(a, b, rectangle_d, sub(rectangle_a, rectangle_d))
    }
}

pub(crate) trait SelectionCursor {
    fn radius_sqr(&self) -> f32;
    fn world_point(&self, point: Vector) -> Vector;
    fn vertices_inside(&self, vertices: &[Vector], triangle: Triangle) -> usize;
    fn is_pointer_in_triangle(&self, vertices: &[Vector], triangle: Triangle) -> bool;
    fn is_edge_inside_cursor(&self, vertices: &[Vector], triangle: Triangle) -> bool;
    fn is_facet_visible(&self, face_normals: &[Vector], facet: usize) -> bool;
}

fn transform_normal(matrix: [[f32; 3]; 3], normal: Vector) -> Vector {
    std::array::from_fn(|row| {
        matrix[row][0] * normal[0] + matrix[row][1] * normal[1] + matrix[row][2] * normal[2]
    })
}

impl SelectionCursor for BrushCursor {
    fn radius_sqr(&self) -> f32 {
        self.radius_sqr
    }

    fn world_point(&self, point: Vector) -> Vector {
        self.mesh_point(point)
    }

    fn vertices_inside(&self, vertices: &[Vector], triangle: Triangle) -> usize {
        triangle
            .vertices
            .iter()
            .filter(|&&index| {
                let point = self.mesh_point(vertices[index as usize]);
                match self.kind {
                    BrushKind::Circle => {
                        let diff = sub(self.center, point);
                        let projected = sub(diff, super::scale(self.dir, dot(diff, self.dir)));
                        squared_norm(projected) < self.radius_sqr
                    }
                    BrushKind::Sphere => self.inside_sphere(point, self.center),
                    BrushKind::Capsule2D => self.inside_capsule2d(point),
                    BrushKind::Capsule3D => self.inside_capsule3d(point),
                }
            })
            .count()
    }

    fn is_pointer_in_triangle(&self, vertices: &[Vector], triangle: Triangle) -> bool {
        let [p1, p2, p3] = triangle.vertices.map(|index| vertices[index as usize]);
        let first = is_circle_pointer_inside_triangle(
            [p1, p2, p3],
            self.center,
            self.dir,
            self.uniform_scaling,
            self.trafo,
        );
        if first {
            return true;
        }
        matches!(self.kind, BrushKind::Capsule2D | BrushKind::Capsule3D)
            && is_circle_pointer_inside_triangle(
                [p1, p2, p3],
                self.second_center,
                self.dir,
                self.uniform_scaling,
                self.trafo,
            )
    }

    fn is_edge_inside_cursor(&self, vertices: &[Vector], triangle: Triangle) -> bool {
        let points = triangle.vertices.map(|index| {
            let point = vertices[index as usize];
            if self.uniform_scaling {
                point
            } else {
                transform_point(self.trafo, point)
            }
        });
        (0..3).any(|side| {
            let a = points[side];
            let b = points[(side + 1) % 3];
            match self.kind {
                BrushKind::Circle => self.edge_inside_circle(a, b),
                BrushKind::Sphere => self.edge_inside_sphere(a, b),
                BrushKind::Capsule2D => self.edge_inside_capsule2d(a, b),
                BrushKind::Capsule3D => {
                    test_line_inside_capsule(a, b, self.center, self.second_center, self.radius)
                }
            }
        })
    }

    fn is_facet_visible(&self, face_normals: &[Vector], facet: usize) -> bool {
        match self.kind {
            BrushKind::Sphere | BrushKind::Capsule3D => true,
            BrushKind::Circle | BrushKind::Capsule2D => {
                // TriangleSelector.cpp:1100-1107.
                let normal = face_normals[facet];
                let normal = if self.uniform_scaling {
                    normal
                } else {
                    transform_normal(self.trafo_normal, normal)
                };
                dot(normal, self.dir) < 0.0
            }
        }
    }
}

impl SelectionCursor for TriangleCursor {
    fn radius_sqr(&self) -> f32 {
        self.radius_sqr
    }

    fn world_point(&self, point: Vector) -> Vector {
        point
    }

    fn vertices_inside(&self, vertices: &[Vector], triangle: Triangle) -> usize {
        TriangleCursor::vertices_inside(self, vertices, triangle)
    }

    fn is_pointer_in_triangle(&self, vertices: &[Vector], triangle: Triangle) -> bool {
        TriangleCursor::is_pointer_in_triangle(self, vertices, triangle)
    }

    fn is_edge_inside_cursor(&self, vertices: &[Vector], triangle: Triangle) -> bool {
        TriangleCursor::is_edge_inside_cursor(self, vertices, triangle)
    }

    fn is_facet_visible(&self, face_normals: &[Vector], facet: usize) -> bool {
        TriangleCursor::is_facet_visible(self, face_normals, facet)
    }
}
