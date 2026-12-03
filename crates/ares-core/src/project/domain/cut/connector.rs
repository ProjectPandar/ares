use super::{CutMesh, Point3d, Transform3d};

pub(super) const CONNECTOR: &str = "Connector-1";
pub(super) const HOLE_OVERLAP: f64 = 0.05;

pub(super) fn point([x, y, z]: [f32; 3]) -> Point3d {
    Point3d::new(f64::from(x), f64::from(y), f64::from(z))
}

pub(super) fn connector_transform(radius: f64, height: f64, center: Point3d) -> Transform3d {
    Transform3d::from_rows([
        [radius, 0.0, 0.0, center.x],
        [0.0, radius, 0.0, center.y],
        [0.0, 0.0, height, center.z],
        [0.0, 0.0, 0.0, 1.0],
    ])
}

// `its_make_cylinder` and `its_make_frustum` with four sectors, centered on creation.
pub(super) fn square_mesh(top_radius: f32) -> CutMesh {
    let mut vertices = vec![
        [0.0, 0.0, -0.5],
        [0.0, 0.0, 0.5],
        [0.0, 1.0, -0.5],
        [0.0, top_radius, 0.5],
    ];
    let mut triangles = Vec::with_capacity(16);
    for sector in 1..4 {
        let angle = (f64::from(sector) * std::f64::consts::FRAC_PI_2) as f32;
        let (sin, cos) = angle.sin_cos();
        vertices.extend([
            [-sin, cos, -0.5],
            [-sin * top_radius, cos * top_radius, 0.5],
        ]);
        let i = 3 + 2 * sector;
        triangles.extend([
            [0, i - 1, i - 3],
            [i, 1, i - 2],
            [i, i - 2, i - 3],
            [i, i - 3, i - 1],
        ]);
    }
    triangles.extend([[0, 2, 8], [3, 1, 9], [9, 2, 3], [9, 8, 2]]);
    CutMesh {
        vertices,
        triangles,
    }
}
