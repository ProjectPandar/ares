//! TriangleSelector.cpp cursor geometry and line intersection (v2.5.5 `3c88cf76`): Circle/Sphere and
//! Capsule2D/Capsule3D edge tests, normal transforms and overhang normal dots.

use super::{Vector, cross, dot, normalized, squared_norm, sub};
use crate::{Point3d, Transform3d};

pub(super) fn add(a: Vector, b: Vector) -> Vector {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub(super) fn transform_point(transform: Transform3d, point: Vector) -> Vector {
    transform.transform_point_f32(Point3d::new(
        f64::from(point[0]),
        f64::from(point[1]),
        f64::from(point[2]),
    ))
}

pub(super) fn scale_factors(transform: Transform3d) -> [f64; 3] {
    let matrix = transform.as_matrix();
    std::array::from_fn(|column| {
        (matrix[0][column] * matrix[0][column]
            + matrix[1][column] * matrix[1][column]
            + matrix[2][column] * matrix[2][column])
            .sqrt()
    })
}

pub(super) fn inverse_transpose(transform: Transform3d) -> [[f32; 3]; 3] {
    let matrix = transform.as_matrix();
    let a = [
        [matrix[0][0], matrix[0][1], matrix[0][2]],
        [matrix[1][0], matrix[1][1], matrix[1][2]],
        [matrix[2][0], matrix[2][1], matrix[2][2]],
    ];
    let cofactor = |row: usize, column: usize| {
        let r1 = (row + 1) % 3;
        let r2 = (row + 2) % 3;
        let c1 = (column + 1) % 3;
        let c2 = (column + 2) % 3;
        a[r1][c1] * a[r2][c2] - a[r1][c2] * a[r2][c1]
    };
    let det = a[0][0] * cofactor(0, 0) + a[0][1] * cofactor(0, 1) + a[0][2] * cofactor(0, 2);
    let inverse = std::array::from_fn::<_, 3, _>(|row| {
        std::array::from_fn::<_, 3, _>(|column| cofactor(column, row) / det)
    });
    std::array::from_fn(|row| std::array::from_fn(|column| inverse[column][row] as f32))
}

pub(super) fn world_normal_dot(
    normal_matrix: [[f32; 3]; 3],
    normal: Vector,
    up_direction: Vector,
) -> f32 {
    let transformed = std::array::from_fn::<f32, 3, _>(|row| {
        normal_matrix[row][0] * normal[0]
            + normal_matrix[row][1] * normal[1]
            + normal_matrix[row][2] * normal[2]
    });
    dot(normalized(transformed), up_direction)
}

pub(super) fn normal_transform(transform_no_translate: Option<Transform3d>) -> [[f32; 3]; 3] {
    transform_no_translate.map_or(
        [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        inverse_transpose,
    )
}

pub(super) fn test_line_inside_sphere(a: Vector, b: Vector, center: Vector, radius: f32) -> bool {
    let radius_sqr = radius * radius;
    let line = sub(b, a);
    let origins = sub(a, center);
    let m_dot_m = dot(origins, origins);
    if m_dot_m <= radius_sqr || squared_norm(sub(b, center)) <= radius_sqr {
        return true;
    }
    let n_dot_n = dot(line, line);
    let m_dot_n = dot(origins, line);
    let eq_a = n_dot_n;
    let eq_b = m_dot_n;
    let eq_c = m_dot_m - radius_sqr;
    let discr = eq_b * eq_b - eq_a * eq_c;
    if discr < 0.0 {
        return false;
    }
    let discr_sqrt = discr.sqrt();
    let t1 = (-eq_b - discr_sqrt) / eq_a;
    if (0.0..=1.0).contains(&t1) {
        return true;
    }
    let t2 = (-eq_b + discr_sqrt) / eq_a;
    (0.0..=1.0).contains(&t2) && discr_sqrt > 0.0
}

pub(super) fn test_line_inside_cylinder(
    a: Vector,
    b: Vector,
    p: Vector,
    q: Vector,
    radius: f32,
) -> bool {
    let direction = sub(q, p);
    let is_point_inside = |point: Vector| {
        let first = sub(p, point);
        let second = sub(q, point);
        dot(first, direction) <= 0.0
            && dot(second, direction) >= 0.0
            && squared_norm(cross(first, direction)).sqrt() / squared_norm(direction).sqrt()
                <= radius
    };
    if is_point_inside(a) || is_point_inside(b) {
        return true;
    }
    let origins = sub(a, p);
    let line = sub(b, a);
    let m_dot_d = dot(origins, direction);
    let n_dot_d = dot(line, direction);
    let d_dot_d = dot(direction, direction);
    let n_dot_n = dot(line, line);
    let m_dot_n = dot(origins, line);
    let m_dot_m = dot(origins, origins);
    let eq_a = d_dot_d * n_dot_n - n_dot_d * n_dot_d;
    let eq_b = d_dot_d * m_dot_n - n_dot_d * m_dot_d;
    let eq_c = d_dot_d * (m_dot_m - radius * radius) - m_dot_d * m_dot_d;
    let discr = eq_b * eq_b - eq_a * eq_c;
    if discr < 0.0 {
        return false;
    }
    let discr_sqrt = discr.sqrt();
    let t1 = (-eq_b - discr_sqrt) / eq_a;
    if (0.0..=1.0).contains(&t1) {
        let endcap = m_dot_d + t1 * n_dot_d;
        if (0.0..=d_dot_d).contains(&endcap) {
            return true;
        }
    }
    let t2 = (-eq_b + discr_sqrt) / eq_a;
    if (0.0..=1.0).contains(&t2) {
        let endcap = m_dot_d + t2 * n_dot_d;
        if (0.0..=d_dot_d).contains(&endcap) {
            return true;
        }
    }
    false
}

pub(super) fn test_line_inside_capsule(
    a: Vector,
    b: Vector,
    p: Vector,
    q: Vector,
    radius: f32,
) -> bool {
    test_line_inside_sphere(a, b, p, radius)
        || test_line_inside_sphere(a, b, q, radius)
        || test_line_inside_cylinder(a, b, p, q, radius)
}

pub(super) fn is_circle_pointer_inside_triangle(
    [p1, p2, p3]: [Vector; 3],
    center: Vector,
    dir: Vector,
    uniform_scaling: bool,
    trafo: Transform3d,
) -> bool {
    let q1 = add(center, dir);
    let q2 = sub(center, dir);
    let signed_volume_sign = |a: Vector, b: Vector, c: Vector, d: Vector| -> bool {
        dot(cross(sub(b, a), sub(c, a)), sub(d, a)) > 0.0
    };
    let [p1, p2, p3] = if uniform_scaling {
        [p1, p2, p3]
    } else {
        [p1, p2, p3].map(|point| transform_point(trafo, point))
    };
    if signed_volume_sign(q1, p1, p2, p3) == signed_volume_sign(q2, p1, p2, p3) {
        return false;
    }
    let positive = signed_volume_sign(q1, q2, p1, p2);
    signed_volume_sign(q1, q2, p2, p3) == positive && signed_volume_sign(q1, q2, p3, p1) == positive
}
