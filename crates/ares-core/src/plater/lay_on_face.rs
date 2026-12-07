//! Lay on Face candidate planes and transforms (`libslic3r/LayOnFace.cpp`).

use std::collections::HashMap;

use crate::geometry::{ConvexHull3d, convex_hull_3d, mesh_normals::face_normal};
use crate::{Point3d, Project, ProjectObject, ProjectVolumeType, Transform3d};

use super::{eigen, selection};

mod ground;
pub(crate) use ground::apply_ground_face;
pub use ground::{GroundFace, GroundFaceOutcome};

#[derive(Clone, Debug, PartialEq)]
pub struct LayOnFacePlane {
    pub outline: Vec<Point3d>,
    pub normal: [f64; 3],
    pub to_plane_frame: Transform3d,
    pub area: f32,
    pub center: Point3d,
}

pub fn lay_on_face_planes(
    object: &ProjectObject,
    instance_matrix: Transform3d,
) -> Vec<LayOnFacePlane> {
    let mut vertices = Vec::new();
    for volume in object
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
    {
        let points: Vec<_> = volume
            .mesh()
            .vertices()
            .iter()
            .map(|point| point.map_f32())
            .collect();
        if let Some(hull) = convex_hull_3d(&points) {
            vertices.extend(hull.vertices.into_iter().map(|[x, y, z]| {
                let point = Point3d::new(f64::from(x), f64::from(y), f64::from(z));
                volume.transform().transform_point(point).map_f32()
            }));
        }
    }
    let Some(hull) = convex_hull_3d(&vertices) else {
        return Vec::new();
    };
    let normals: Vec<_> = hull
        .facets
        .iter()
        .map(|[a, b, c]| {
            face_normal(
                hull.vertices[*a as usize],
                hull.vertices[*b as usize],
                hull.vertices[*c as usize],
            )
        })
        .collect();
    let neighbors = facet_neighbors(&hull.facets);
    let mut visited = vec![false; hull.facets.len()];
    let mut planes = Vec::new();
    for start in 0..hull.facets.len() {
        if visited[start] {
            continue;
        }
        let outline = coplanar_outline(&hull, &normals, &neighbors, &mut visited, start);
        let normal = normals[start].map(f64::from);
        let outline = outline
            .into_iter()
            .map(|point| outline_transform(instance_matrix, point))
            .collect::<Vec<_>>();
        if outline.len() == 3 && triangle_side_too_short(&outline) {
            continue;
        }
        let normal_transformed = plane_inverse3(linear(instance_matrix))
            .transpose()
            .map_vector(normal);
        let to_plane_frame = eigen::two_vector_transform(normal_transformed, [0., 0., 1.]);
        let polygon = outline
            .iter()
            .map(|point| outline_transform(to_plane_frame, [point.x, point.y, point.z]))
            .collect();
        let polygon = plane_outline(polygon);
        let area = polygon_area(&polygon) as f32;
        if area < 5. || has_sharp_angle(&polygon) {
            continue;
        }
        let centroid = centroid(&polygon);
        let center = inverse(instance_matrix)
            .transform_point(inverse(to_plane_frame).transform_point(centroid));
        planes.push(LayOnFacePlane {
            outline: polygon,
            normal,
            to_plane_frame,
            area,
            center,
        });
    }
    planes.sort_by(|a, b| b.area.partial_cmp(&a.area).unwrap());
    planes
}

pub fn lay_on_face_rotation(
    normal: [f64; 3],
    instance_matrix_no_offset: Transform3d,
) -> Transform3d {
    // LayOnFace.cpp:216-230 normalizes tnormal before Quaterniond
    // normalizes both operands again. The mesh normal was widened from f32.
    let transformed =
        eigen::normalized3(normal_matrix(instance_matrix_no_offset).map_vector(normal));
    let down = [0., 0., -1.];
    if dot(transformed, down) < -1. + 1e-9 {
        // AngleAxisd(PI, UnitX). Eigen/src/Geometry/AngleAxis.h:218-243.
        let (sin, cos) = std::f64::consts::PI.sin_cos();
        return Transform3d::from_rows([
            [1., 0., 0., 0.],
            [0., cos, -sin, 0.],
            [0., sin, cos, 0.],
            [0., 0., 0., 1.],
        ]);
    }
    eigen::two_vector_transform(transformed, down)
}

pub(crate) fn lay_on_face_instance(
    project: &mut Project,
    object: usize,
    instance: usize,
    normal: [f64; 3],
) {
    let key = (object, instance);
    let old = project.objects()[object].instances()[instance].transform();
    let rotation = lay_on_face_rotation(normal, old.without_translation());
    let matrix = old.as_matrix();
    let offset = Transform3d::from_rows([
        [1., 0., 0., matrix[0][3]],
        [0., 1., 0., matrix[1][3]],
        [0., 0., 1., matrix[2][3]],
        [0., 0., 0., 1.],
    ]);
    project.set_instance_transform(
        object,
        instance,
        offset.then(rotation).then(old.without_translation()),
    );
    let bbox = selection::instance_bounding_box(project, key);
    let mut placed = *project.objects()[object].instances()[instance]
        .transform()
        .as_matrix();
    placed[2][3] -= bbox.0[2];
    project.set_instance_transform(object, instance, Transform3d::from_rows(placed));
}

fn coplanar_outline(
    hull: &ConvexHull3d,
    normals: &[[f32; 3]],
    neighbors: &[[Option<usize>; 3]],
    visited: &mut [bool],
    start: usize,
) -> Vec<[f64; 3]> {
    visited[start] = true;
    let reference = normals[start];
    let mut queue = vec![start];
    let mut outline = Vec::new();
    while let Some(facet) = queue.pop() {
        let normal = normals[facet];
        if normal
            .iter()
            .zip(reference)
            .any(|(a, b)| (a - b).abs() >= 0.001)
        {
            continue;
        }
        visited[facet] = true;
        for &vertex in &hull.facets[facet] {
            outline.push(hull.vertices[vertex as usize].map(f64::from));
        }
        for neighbor in neighbors[facet].into_iter().flatten() {
            if !visited[neighbor] {
                queue.push(neighbor);
            }
        }
    }
    outline
}

fn facet_neighbors(facets: &[[u32; 3]]) -> Vec<[Option<usize>; 3]> {
    let mut neighbors = vec![[None; 3]; facets.len()];
    let mut edges = HashMap::new();
    for (facet, [a, b, c]) in facets.iter().copied().enumerate() {
        for (slot, edge) in [[a, b], [b, c], [c, a]].into_iter().enumerate() {
            let key = if edge[0] < edge[1] {
                edge
            } else {
                [edge[1], edge[0]]
            };
            if let Some((other, other_slot)) = edges.insert(key, (facet, slot)) {
                neighbors[facet][slot] = Some(other);
                neighbors[other][other_slot] = Some(facet);
            }
        }
    }
    neighbors
}

fn outline_transform(transform: Transform3d, point: [f64; 3]) -> Point3d {
    // Point.cpp:38–52 uses Eigen's batched homogeneous product. The
    // first two rows use the SSE2 packet accumulation; the scalar tail
    // uses the fixed-size reduction. Translation is added afterward.
    let rows = transform.as_matrix();
    let component = |row: usize| {
        let [x, y, z] = std::array::from_fn(|column| rows[row][column] * point[column]);
        let linear = if row == 2 { x + (y + z) } else { (x + y) + z };
        linear + rows[row][3]
    };
    Point3d::new(component(0), component(1), component(2))
}

fn triangle_side_too_short(points: &[Point3d]) -> bool {
    [[0, 1], [0, 2], [1, 2]]
        .into_iter()
        .any(|[a, b]| distance(points[a], points[b]) < 1.)
}

fn bounds_size(points: &[Point3d]) -> [f64; 2] {
    let mut min = [f64::MAX; 2];
    let mut max = [f64::MIN; 2];
    for point in points {
        for axis in 0..2 {
            min[axis] = min[axis].min([point.x, point.y][axis]);
            max[axis] = max[axis].max([point.x, point.y][axis]);
        }
    }
    [max[0] - min[0], max[1] - min[1]]
}

fn plane_outline(mut points: Vec<Point3d>) -> Vec<Point3d> {
    // LayOnFace.cpp:113–118 stores the normalization factor as float.
    let [width, height] = bounds_size(&points);
    let scale = f64::from((1. / width).min(1. / height) as f32);
    for point in &mut points {
        point.x *= scale;
        point.y *= scale;
    }
    let mut hull = convex_hull_2d(&mut points);
    // Eigen's scale inverse multiplies every cofactor by the reciprocal
    // determinant. Even the unscaled Z coefficient can round.
    let determinant = scale * scale;
    let reciprocal = 1. / determinant;
    for point in &mut hull {
        point.x *= scale * reciprocal;
        point.y *= scale * reciprocal;
        point.z *= determinant * reciprocal;
    }
    hull
}

fn convex_hull_2d(points: &mut [Point3d]) -> Vec<Point3d> {
    use crate::arrangement::SCALING_FACTOR;

    points.sort_by(|a, b| {
        let equal = std::cmp::Ordering::Equal;
        a.x.partial_cmp(&b.x)
            .unwrap_or(equal)
            .then_with(|| a.y.partial_cmp(&b.y).unwrap_or(equal))
    });
    // Geometry/ConvexHull.cpp:50–105 keeps floating vertices but tests turns
    // after truncating XY to scaled integers.
    let fixed = |point: Point3d| {
        [point.x, point.y].map(|value| i128::from((value / SCALING_FACTOR) as i64))
    };
    let turn = |a: Point3d, b: Point3d, c: Point3d| {
        let [[ax, ay], [bx, by], [cx, cy]] = [fixed(a), fixed(b), fixed(c)];
        (bx - ax) * (cy - ay) > (by - ay) * (cx - ax)
    };
    let mut hull = Vec::with_capacity(points.len());
    for reverse in [false, true] {
        let floor = if reverse { hull.len() + 1 } else { 2 };
        for i in 0..points.len() - usize::from(reverse) {
            let point = points[if reverse { points.len() - 2 - i } else { i }];
            while hull.len() >= floor && !turn(hull[hull.len() - 2], hull[hull.len() - 1], point) {
                hull.pop();
            }
            hull.push(point);
        }
    }
    hull.pop();
    hull
}

fn polygon_area(points: &[Point3d]) -> f64 {
    0.5 * points
        .iter()
        .enumerate()
        .map(|(index, point)| {
            let next = points[(index + 1) % points.len()];
            point.x * next.y - next.x * point.y
        })
        .sum::<f64>()
        .abs()
}

fn has_sharp_angle(points: &[Point3d]) -> bool {
    let threshold = (std::f64::consts::PI / 180.).cos();
    points.iter().enumerate().any(|(index, current)| {
        let previous = points[(index + points.len() - 1) % points.len()];
        let next = points[(index + 1) % points.len()];
        dot(
            normalize(sub(previous, *current)),
            normalize(sub(next, *current)),
        ) > threshold
    })
}

fn centroid(points: &[Point3d]) -> Point3d {
    let sum = points.iter().fold([0.; 3], |sum, point| {
        [sum[0] + point.x, sum[1] + point.y, sum[2] + point.z]
    });
    Point3d::new(
        sum[0] / points.len() as f64,
        sum[1] / points.len() as f64,
        sum[2] / points.len() as f64,
    )
}

fn distance(a: Point3d, b: Point3d) -> f64 {
    let d = sub(a, b);
    dot(d, d).sqrt()
}

fn sub(a: Point3d, b: Point3d) -> [f64; 3] {
    [a.x - b.x, a.y - b.y, a.z - b.z]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn normalize(value: [f64; 3]) -> [f64; 3] {
    let length = dot(value, value).sqrt();
    value.map(|component| component / length)
}

fn normal_matrix(transform: Transform3d) -> Matrix3 {
    inverse3(linear(transform)).transpose()
}

fn linear(transform: Transform3d) -> Matrix3 {
    let matrix = transform.as_matrix();
    std::array::from_fn(|row| std::array::from_fn(|column| matrix[row][column]))
}

fn inverse(transform: Transform3d) -> Transform3d {
    let matrix = transform.as_matrix();
    let inverse_linear = plane_inverse3(linear(transform));
    let offset = [matrix[0][3], matrix[1][3], matrix[2][3]];
    let translation = multiply_vector(inverse_linear, offset.map(|value| -value));
    let mut rows = [[0.; 4]; 4];
    for row in 0..3 {
        rows[row][..3].copy_from_slice(&inverse_linear[row]);
        rows[row][3] = translation[row];
    }
    rows[3][3] = 1.;
    Transform3d::from_rows(rows)
}

type Matrix3 = [[f64; 3]; 3];

fn inverse3(matrix: Matrix3) -> Matrix3 {
    let determinant = matrix[0][0] * (matrix[1][1] * matrix[2][2] - matrix[1][2] * matrix[2][1])
        - matrix[0][1] * (matrix[1][0] * matrix[2][2] - matrix[1][2] * matrix[2][0])
        + matrix[0][2] * (matrix[1][0] * matrix[2][1] - matrix[1][1] * matrix[2][0]);
    std::array::from_fn(|row| {
        std::array::from_fn(|column| cofactor3(matrix, column, row) / determinant)
    })
}

fn plane_inverse3(matrix: Matrix3) -> Matrix3 {
    // Eigen/src/LU/InverseImpl.h expands the first column and multiplies
    // the transposed cofactor matrix by a single reciprocal determinant.
    let [x, y, z] = std::array::from_fn(|row| matrix[row][0] * cofactor3(matrix, row, 0));
    let reciprocal = 1. / (x + (y + z));
    std::array::from_fn(|row| {
        std::array::from_fn(|column| cofactor3(matrix, column, row) * reciprocal)
    })
}

fn cofactor3(matrix: Matrix3, row: usize, column: usize) -> f64 {
    let (r1, r2) = ((row + 1) % 3, (row + 2) % 3);
    let (c1, c2) = ((column + 1) % 3, (column + 2) % 3);
    matrix[r1][c1] * matrix[r2][c2] - matrix[r1][c2] * matrix[r2][c1]
}

fn multiply_vector(matrix: Matrix3, value: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|row| dot(matrix[row], value))
}

trait Point3Ext {
    fn map_f32(self) -> [f32; 3];
}

impl Point3Ext for Point3d {
    fn map_f32(self) -> [f32; 3] {
        [self.x as f32, self.y as f32, self.z as f32]
    }
}

trait Matrix3Ext {
    fn map_vector(self, value: [f64; 3]) -> [f64; 3];
    fn transpose(self) -> Self;
}

impl Matrix3Ext for Matrix3 {
    fn map_vector(self, value: [f64; 3]) -> [f64; 3] {
        multiply_vector(self, value)
    }
    fn transpose(self) -> Self {
        std::array::from_fn(|row| std::array::from_fn(|column| self[column][row]))
    }
}
