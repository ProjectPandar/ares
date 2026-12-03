//! Lay on Face candidate planes and transforms (`libslic3r/LayOnFace.cpp`).

use std::collections::HashMap;

use crate::geometry::{ConvexHull3d, convex_hull_3d};
use crate::{Point3d, ProjectObject, ProjectVolumeType, Transform3d};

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
            .map(|point| volume.transform().transform_point(*point).map_f32())
            .collect();
        if let Some(hull) = convex_hull_3d(&points) {
            vertices.extend(hull.vertices);
        }
    }
    let Some(hull) = convex_hull_3d(&vertices) else {
        return Vec::new();
    };
    let neighbors = facet_neighbors(&hull.facets);
    let mut visited = vec![false; hull.facets.len()];
    let mut planes = Vec::new();
    for start in 0..hull.facets.len() {
        if visited[start] {
            continue;
        }
        let outline = coplanar_outline(&hull, &neighbors, &mut visited, start);
        let normal = hull.normals[start].map(f64::from);
        let outline = outline
            .into_iter()
            .map(|[x, y, z]| instance_matrix.transform_point(Point3d::new(x, y, z)))
            .collect::<Vec<_>>();
        if outline.len() == 3 && triangle_side_too_short(&outline) {
            continue;
        }
        let normal_transformed = normal_matrix(instance_matrix).map_vector(normal);
        let to_plane_frame = rotation_between(normal_transformed, [0., 0., 1.]);
        let mut polygon: Vec<_> = outline
            .iter()
            .map(|point| to_plane_frame.transform_point(*point))
            .collect();
        let size = bounds_size(&polygon);
        let scale = (1. / size[0]).min(1. / size[1]);
        polygon = polygon
            .into_iter()
            .map(|point| Point3d::new(point.x * scale, point.y * scale, point.z))
            .collect();
        polygon = convex_hull_2d(&polygon);
        polygon = polygon
            .into_iter()
            .map(|point| Point3d::new(point.x / scale, point.y / scale, point.z))
            .collect();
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
    let transformed = normal_matrix(instance_matrix_no_offset).map_vector(normal);
    let down = [0., 0., -1.];
    if dot(normalize(transformed), down) < -1. + 1e-9 {
        return rotation_axis([1., 0., 0.], std::f64::consts::PI);
    }
    rotation_between(transformed, down)
}

fn coplanar_outline(
    hull: &ConvexHull3d,
    neighbors: &[[Option<usize>; 3]],
    visited: &mut [bool],
    start: usize,
) -> Vec<[f64; 3]> {
    visited[start] = true;
    let reference = hull.normals[start];
    let mut queue = vec![start];
    let mut outline = Vec::new();
    while let Some(facet) = queue.pop() {
        let normal = hull.normals[facet];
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

fn convex_hull_2d(points: &[Point3d]) -> Vec<Point3d> {
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    sorted.dedup_by(|a, b| a.x == b.x && a.y == b.y);
    let turn = |a: Point3d, b: Point3d, c: Point3d| {
        (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x) > 0.
    };
    let mut hull = Vec::with_capacity(sorted.len() * 2);
    for point in &sorted {
        while hull.len() >= 2 && !turn(hull[hull.len() - 2], hull[hull.len() - 1], *point) {
            hull.pop();
        }
        hull.push(*point);
    }
    let lower_end = hull.len() + 1;
    for point in sorted[..sorted.len() - 1].iter().rev() {
        while hull.len() >= lower_end && !turn(hull[hull.len() - 2], hull[hull.len() - 1], *point) {
            hull.pop();
        }
        hull.push(*point);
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

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normalize(value: [f64; 3]) -> [f64; 3] {
    let length = dot(value, value).sqrt();
    value.map(|component| component / length)
}

fn rotation_between(from: [f64; 3], to: [f64; 3]) -> Transform3d {
    let from = normalize(from);
    let to = normalize(to);
    let dot_product = dot(from, to);
    if dot_product > 1. - 1e-12 {
        return Transform3d::IDENTITY;
    }
    if dot_product < -1. + 1e-12 {
        let axis = if from[0].abs() < from[1].abs() {
            [1., 0., 0.]
        } else {
            [0., 1., 0.]
        };
        return rotation_axis(normalize(cross(from, axis)), std::f64::consts::PI);
    }
    let vector = cross(from, to);
    let scale = (2. * (1. + dot_product)).sqrt();
    let quaternion = [
        scale * 0.5,
        vector[0] / scale,
        vector[1] / scale,
        vector[2] / scale,
    ];
    quaternion_transform(quaternion)
}

fn rotation_axis(axis: [f64; 3], angle: f64) -> Transform3d {
    let axis = normalize(axis);
    let (sin, cos) = (0.5 * angle).sin_cos();
    quaternion_transform([cos, axis[0] * sin, axis[1] * sin, axis[2] * sin])
}

fn quaternion_transform([w, x, y, z]: [f64; 4]) -> Transform3d {
    Transform3d::from_rows([
        [
            1. - 2. * (y * y + z * z),
            2. * (x * y - z * w),
            2. * (x * z + y * w),
            0.,
        ],
        [
            2. * (x * y + z * w),
            1. - 2. * (x * x + z * z),
            2. * (y * z - x * w),
            0.,
        ],
        [
            2. * (x * z - y * w),
            2. * (y * z + x * w),
            1. - 2. * (x * x + y * y),
            0.,
        ],
        [0., 0., 0., 1.],
    ])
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
    let inverse_linear = inverse3(linear(transform));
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
    let cofactor = |row: usize, column: usize| {
        let (r1, r2) = ((row + 1) % 3, (row + 2) % 3);
        let (c1, c2) = ((column + 1) % 3, (column + 2) % 3);
        matrix[r1][c1] * matrix[r2][c2] - matrix[r1][c2] * matrix[r2][c1]
    };
    std::array::from_fn(|row| std::array::from_fn(|column| cofactor(column, row) / determinant))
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
