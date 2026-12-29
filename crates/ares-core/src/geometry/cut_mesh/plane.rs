//! Arbitrary-plane cut caps built from the existing z-cut triangulation.

use crate::SliceError;

use super::{cut_mesh, equal};

/// A closed mesh cut by an arbitrary plane: the cap triangles on the plane, in the mesh's own coordinates.
/// `normal` is normalised internally; the plane is `normal · x = offset`; cap normals face `normal`.
pub fn cut_closed_mesh_with_plane(
    vertices: &[[f32; 3]],
    triangles: &[[u32; 3]],
    normal: [f64; 3],
    offset: f64,
) -> Result<Vec<[[f32; 3]; 3]>, SliceError> {
    let len = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    if !len.is_finite() || len == 0.0 {
        return Err(SliceError::InvalidInput(
            "section plane normal is zero".into(),
        ));
    }
    let n = [normal[0] / len, normal[1] / len, normal[2] / len];
    let helper = if n[0].abs() <= n[1].abs() && n[0].abs() <= n[2].abs() {
        [1.0, 0.0, 0.0]
    } else if n[1].abs() <= n[2].abs() {
        [0.0, 1.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let unit = |a: [f64; 3]| {
        let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
        [a[0] / l, a[1] / l, a[2] / l]
    };
    let u = unit(cross(helper, n));
    let v = cross(n, u);
    let dot = |a: [f64; 3], p: [f32; 3]| {
        a[0] * f64::from(p[0]) + a[1] * f64::from(p[1]) + a[2] * f64::from(p[2])
    };
    let transformed: Vec<[f32; 3]> = vertices
        .iter()
        .map(|&p| [dot(u, p) as f32, dot(v, p) as f32, dot(n, p) as f32])
        .collect();
    let z = offset as f32;
    let [_, lower] = cut_mesh(transformed, triangles, z)?;
    let on_plane = |id: u32| equal(lower.vertices[id as usize][2], z);
    let mut cap = Vec::new();
    for &[a, b, c] in &lower.triangles {
        if !(on_plane(a) && on_plane(b) && on_plane(c)) {
            continue;
        }
        let point = |id: u32| {
            let p = lower.vertices[id as usize];
            let axis = |a: [f64; 3], b: [f64; 3], c: [f64; 3], index: usize| {
                (a[index] * f64::from(p[0])
                    + b[index] * f64::from(p[1])
                    + c[index] * f64::from(p[2])) as f32
            };
            [axis(u, v, n, 0), axis(u, v, n, 1), axis(u, v, n, 2)]
        };
        let mut tri = [point(a), point(b), point(c)];
        let e1 = [
            tri[1][0] - tri[0][0],
            tri[1][1] - tri[0][1],
            tri[1][2] - tri[0][2],
        ];
        let e2 = [
            tri[2][0] - tri[0][0],
            tri[2][1] - tri[0][1],
            tri[2][2] - tri[0][2],
        ];
        let normal = [
            f64::from(e1[1]) * f64::from(e2[2]) - f64::from(e1[2]) * f64::from(e2[1]),
            f64::from(e1[2]) * f64::from(e2[0]) - f64::from(e1[0]) * f64::from(e2[2]),
            f64::from(e1[0]) * f64::from(e2[1]) - f64::from(e1[1]) * f64::from(e2[0]),
        ];
        if normal[0] * n[0] + normal[1] * n[1] + normal[2] * n[2] < 0.0 {
            tri.swap(1, 2);
        }
        cap.push(tri);
    }
    Ok(cap)
}

/// The signed distance of a point from a section plane `normal · x = offset`; positive on the kept side.
pub fn section_plane_distance(normal: [f64; 3], offset: f64, point: [f64; 3]) -> f64 {
    normal[0] * point[0] + normal[1] * point[1] + normal[2] * point[2] - offset
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube() -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
        let vertices = vec![
            [-1.0, -1.0, -1.0],
            [1.0, -1.0, -1.0],
            [1.0, 1.0, -1.0],
            [-1.0, 1.0, -1.0],
            [-1.0, -1.0, 1.0],
            [1.0, -1.0, 1.0],
            [1.0, 1.0, 1.0],
            [-1.0, 1.0, 1.0],
        ];
        let triangles = vec![
            [4, 5, 6],
            [4, 6, 7],
            [0, 2, 1],
            [0, 3, 2],
            [0, 1, 5],
            [0, 5, 4],
            [3, 7, 6],
            [3, 6, 2],
            [0, 4, 7],
            [0, 7, 3],
            [1, 2, 6],
            [1, 6, 5],
        ];
        (vertices, triangles)
    }

    #[test]
    fn plane_cut_returns_cap_triangles_in_mesh_coordinates() {
        let (vertices, triangles) = cube();
        let cap = cut_closed_mesh_with_plane(&vertices, &triangles, [1.0, 0.0, 0.0], 0.0).unwrap();
        assert!(!cap.is_empty());
        let mut area = 0.0;
        for tri in &cap {
            for p in tri {
                assert!(p[0].abs() < 1e-3, "{p:?}");
                assert!(p[1] >= -1.001 && p[1] <= 1.001 && p[2] >= -1.001 && p[2] <= 1.001);
            }
            let a = [
                tri[1][0] - tri[0][0],
                tri[1][1] - tri[0][1],
                tri[1][2] - tri[0][2],
            ];
            let b = [
                tri[2][0] - tri[0][0],
                tri[2][1] - tri[0][1],
                tri[2][2] - tri[0][2],
            ];
            let cross = [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ];
            assert!(cross[0] > 0.0, "cap normal faces +x: {cross:?}");
            area += 0.5 * (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
        }
        assert!((area - 4.0).abs() < 1e-3, "area {area}");
    }

    #[test]
    fn arbitrary_plane_keeps_shape_and_distance_sign() {
        let (vertices, triangles) = cube();
        let cap = cut_closed_mesh_with_plane(&vertices, &triangles, [0.0, 1.0, 1.0], 0.0).unwrap();
        assert!(!cap.is_empty());
        let mut area = 0.0;
        for tri in &cap {
            for p in tri {
                assert!((f64::from(p[1]) + f64::from(p[2])).abs() < 5e-3);
            }
            let a = [
                tri[1][0] - tri[0][0],
                tri[1][1] - tri[0][1],
                tri[1][2] - tri[0][2],
            ];
            let b = [
                tri[2][0] - tri[0][0],
                tri[2][1] - tri[0][1],
                tri[2][2] - tri[0][2],
            ];
            let cross = [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ];
            area += 0.5 * (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
        }
        assert!(
            (f64::from(area) - 4.0 * 2.0_f64.sqrt()).abs() < 5e-2,
            "area {area}"
        );
        assert!(section_plane_distance([0.0, 1.0, 1.0], 0.0, [0.0, 1.0, 1.0]) > 0.0);
        assert!(section_plane_distance([0.0, 1.0, 1.0], 0.0, [0.0, -1.0, -1.0]) < 0.0);
    }
}
