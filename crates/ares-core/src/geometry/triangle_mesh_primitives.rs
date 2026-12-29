//! `TriangleMesh.cpp:902-1180` primitive mesh generators (`its_make_*`).
//! Vertex and triangle order, float/double rounding and loop bounds match
//! the pinned upstream C++ verbatim.

use crate::scalar_math::{cos_f64, sin_f64, sincosf};

pub(crate) type IndexedTriangleSet = (Vec<[f32; 3]>, Vec<[u32; 3]>);

/// `its_make_cube(xd, yd, zd)` (`TriangleMesh.cpp:902-912`).
pub(crate) fn its_make_cube(xd: f64, yd: f64, zd: f64) -> IndexedTriangleSet {
    let (x, y, z) = (xd as f32, yd as f32, zd as f32);
    (
        vec![
            [x, y, 0.0],
            [x, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            [0.0, y, 0.0],
            [x, y, z],
            [0.0, y, z],
            [0.0, 0.0, z],
            [x, 0.0, z],
        ],
        vec![
            [0, 1, 2],
            [0, 2, 3],
            [4, 5, 6],
            [4, 6, 7],
            [0, 4, 7],
            [0, 7, 1],
            [1, 7, 6],
            [1, 6, 2],
            [2, 6, 5],
            [2, 5, 3],
            [4, 0, 3],
            [4, 3, 5],
        ],
    )
}

/// `Eigen::Rotation2Df(angle) * Eigen::Vector2f(0, y)`: the constructor's
/// `Scalar` parameter widens/cuts the double angle to binary32 first, and the
/// product runs in binary32.
fn rotation_2d_y(angle: f64, y: f32) -> [f32; 2] {
    let (sin, cos) = sincosf::sin_cos(angle as f32);
    [cos * 0.0 - sin * y, sin * 0.0 + cos * y]
}

/// `its_make_cylinder(r, h, fa)` (`TriangleMesh.cpp:936-975`).
pub(crate) fn its_make_cylinder(r: f64, h: f64, fa: f64) -> IndexedTriangleSet {
    let n_steps = (2.0 * std::f64::consts::PI / fa).ceil() as usize;
    let angle_step = 2.0 * std::f64::consts::PI / n_steps as f64;
    let mut vertices = Vec::with_capacity(2 * n_steps + 2);
    let mut facets = Vec::with_capacity(4 * n_steps);
    vertices.push([0.0, 0.0, 0.0]);
    vertices.push([0.0, 0.0, h as f32]);
    let p = rotation_2d_y(0.0, r as f32);
    vertices.push([p[0], p[1], 0.0]);
    vertices.push([p[0], p[1], h as f32]);
    for i in 1..n_steps {
        let p = rotation_2d_y(angle_step * i as f64, r as f32);
        vertices.push([p[0], p[1], 0.0]);
        vertices.push([p[0], p[1], h as f32]);
        let id = (vertices.len() - 1) as i32;
        facets.push([0, (id - 1) as u32, (id - 3) as u32]);
        facets.push([id as u32, 1, (id - 2) as u32]);
        facets.push([id as u32, (id - 2) as u32, (id - 3) as u32]);
        facets.push([id as u32, (id - 3) as u32, (id - 1) as u32]);
    }
    let id = (vertices.len() - 1) as i32;
    facets.push([0, 2, (id - 1) as u32]);
    facets.push([3, 1, id as u32]);
    facets.push([id as u32, 2, 3]);
    facets.push([id as u32, (id - 1) as u32, 2]);
    (vertices, facets)
}

/// `its_make_torus(r, h, fa_major, fa_minor)` (`TriangleMesh.cpp:1027-1076`).
pub(crate) fn its_make_torus(r: f64, h: f64, fa_major: f64, fa_minor: f64) -> IndexedTriangleSet {
    let n_major = (2.0 * std::f64::consts::PI / fa_major).ceil() as usize;
    let n_minor = (2.0 * std::f64::consts::PI / fa_minor).ceil() as usize;
    let major_step = 2.0 * std::f64::consts::PI / n_major as f64;
    let minor_step = 2.0 * std::f64::consts::PI / n_minor as f64;
    let mut vertices = Vec::with_capacity(n_major * n_minor);
    let mut facets = Vec::with_capacity(n_major * n_minor * 2);
    for i in 0..n_major {
        let major_angle = i as f64 * major_step;
        let (cos_major, sin_major) = (cos_f64(major_angle), sin_f64(major_angle));
        for j in 0..n_minor {
            let minor_angle = j as f64 * minor_step;
            let (cos_minor, sin_minor) = (cos_f64(minor_angle), sin_f64(minor_angle));
            let x = ((r + h * cos_minor) * cos_major) as f32;
            let y = ((r + h * cos_minor) * sin_major) as f32;
            let z = (h * sin_minor) as f32;
            vertices.push([x, y, z]);
        }
    }
    for i in 0..n_major {
        let inext = (i + 1) % n_major;
        for j in 0..n_minor {
            let jnext = (j + 1) % n_minor;
            let v0 = (i * n_minor + j) as u32;
            let v1 = (inext * n_minor + j) as u32;
            let v2 = (inext * n_minor + jnext) as u32;
            let v3 = (i * n_minor + jnext) as u32;
            facets.push([v0, v1, v2]);
            facets.push([v0, v2, v3]);
        }
    }
    (vertices, facets)
}

/// `its_make_cone(r, h, fa)` (`TriangleMesh.cpp:1079-1103`).
pub(crate) fn its_make_cone(r: f64, h: f64, fa: f64) -> IndexedTriangleSet {
    let mut vertices = Vec::new();
    let mut facets = Vec::new();
    vertices.push([0.0, 0.0, 0.0]);
    vertices.push([0.0, 0.0, h as f32]);
    let mut i: u32 = 0;
    let mut angle = 0.0_f64;
    while angle < 2.0 * std::f64::consts::PI {
        vertices.push([
            (r * cos_f64(angle)) as f32,
            (r * sin_f64(angle)) as f32,
            0.0,
        ]);
        if angle > 0.0 {
            facets.push([0, i + 2, i + 1]);
            facets.push([1, i + 1, i + 2]);
        }
        i += 1;
        angle += fa;
    }
    facets.push([0, 2, i + 1]);
    facets.push([1, i + 1, 2]);
    (vertices, facets)
}

fn next_sphere_index(k: i32, j: i32, sector_count: i32, first: i32) -> i32 {
    if j + 1 == sector_count { first } else { k + 1 }
}

/// `its_make_sphere(radius, fa)` (`TriangleMesh.cpp:1128-1181`).
pub(crate) fn its_make_sphere(radius: f64, fa: f64) -> IndexedTriangleSet {
    let sector_count = (2.0 * std::f64::consts::PI / fa).ceil() as i32;
    let stack_count = (std::f64::consts::PI / fa).ceil() as i32;
    let sector_step = (2.0 * std::f64::consts::PI / f64::from(sector_count)) as f32;
    let stack_step = (std::f64::consts::PI / f64::from(stack_count)) as f32;
    let mut vertices = Vec::new();
    for i in 0..=stack_count {
        let stack_angle = 0.5 * std::f64::consts::PI - f64::from(stack_step * i as f32);
        let xy = radius * cos_f64(stack_angle);
        let z = radius * sin_f64(stack_angle);
        if i == 0 || i == stack_count {
            vertices.push([xy as f32, 0.0, z as f32]);
        } else {
            for j in 0..sector_count {
                let sector_angle = f64::from(sector_step * j as f32);
                let x = xy * cos_f64(sector_angle);
                let y = xy * sin_f64(sector_angle);
                vertices.push([x as f32, y as f32, z as f32]);
            }
        }
    }
    let mut facets = Vec::new();
    for i in 0..stack_count {
        let mut k1 = if i == 0 {
            0
        } else {
            1 + (i - 1) * sector_count
        };
        let k1_first = k1;
        let mut k2 = if i == 0 { 1 } else { k1 + sector_count };
        let k2_first = k2;
        for j in 0..sector_count {
            let k1_next = if i == 0 {
                k1
            } else {
                next_sphere_index(k1, j, sector_count, k1_first)
            };
            let k2_next = if i + 1 == stack_count {
                k2
            } else {
                next_sphere_index(k2, j, sector_count, k2_first)
            };
            if i != 0 {
                facets.push([k1 as u32, k2 as u32, k1_next as u32]);
            }
            if i + 1 != stack_count {
                facets.push([k1_next as u32, k2 as u32, k2_next as u32]);
            }
            k1 = k1_next;
            k2 = k2_next;
        }
    }
    (vertices, facets)
}
