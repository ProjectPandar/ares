use super::{CutMesh, Point3d, Transform3d, center_vertices, snap};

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

pub(super) fn connector_rotation(z_angle_degrees: f32) -> Transform3d {
    let angle = f64::from(std::f32::consts::PI * z_angle_degrees / 180.0);
    let (sin, cos) = angle.sin_cos();
    Transform3d::from_rows([
        [cos, sin, 0.0, 0.0],
        [-sin, cos, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ])
}

pub(super) fn square_mesh(top_radius: f32) -> CutMesh {
    radial_mesh(top_radius, 4)
}

// `its_make_cylinder` and `its_make_frustum`, centered on creation.
pub(super) fn radial_mesh(top_radius: f32, sectors: u32) -> CutMesh {
    let mut vertices = radial_vertices(top_radius, sectors);
    // Model.cpp centers the mesh before the gizmo sets the connector transform.
    center_vertices(&mut vertices);
    CutMesh {
        vertices,
        triangles: radial_triangles(sectors),
    }
}

pub(super) fn radial_vertices(top_radius: f32, sectors: u32) -> Vec<[f32; 3]> {
    let mut vertices = Vec::with_capacity((2 * sectors + 2) as usize);
    vertices.extend([
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, 1.0, 0.0],
        [0.0, top_radius, 1.0],
    ]);
    let angle_step = std::f64::consts::TAU / f64::from(sectors);
    for sector in 1..sectors {
        let angle = (f64::from(sector) * angle_step) as f32;
        let (sin, cos) = crate::scalar_math::sincosf::sin_cos(angle);
        vertices.extend([[-sin, cos, 0.0], [-sin * top_radius, cos * top_radius, 1.0]]);
    }
    vertices
}

fn radial_triangles(sectors: u32) -> Vec<[u32; 3]> {
    let mut triangles = Vec::with_capacity((4 * sectors) as usize);
    for sector in 1..sectors {
        let i = 3 + 2 * sector;
        triangles.extend([
            [0, i - 1, i - 3],
            [i, 1, i - 2],
            [i, i - 2, i - 3],
            [i, i - 3, i - 1],
        ]);
    }
    let last = 2 * sectors + 1;
    triangles.extend([
        [0, 2, last - 1],
        [3, 1, last],
        [last, 2, 3],
        [last, last - 1, 2],
    ]);
    triangles
}

pub(crate) fn connector_unit_bounds(
    attributes: &crate::project::CutConnectorAttributes,
    space: f32,
    bulge: f32,
) -> ([f64; 3], [f64; 3]) {
    use crate::project::{CutConnectorShape, CutConnectorStyle, CutConnectorType};
    let sectors = match attributes.shape {
        CutConnectorShape::Triangle => 3,
        CutConnectorShape::Square => 4,
        CutConnectorShape::Hexagon => 6,
        CutConnectorShape::Circle => 360,
    };
    let vertices: Vec<[f32; 3]> = if attributes.kind == CutConnectorType::Snap {
        snap::snap_mesh([space, bulge]).vertices
    } else if attributes.style == CutConnectorStyle::Prism {
        radial_vertices(1.0, sectors)
    } else if attributes.kind == CutConnectorType::Plug {
        radial_vertices(0.5, sectors)
    } else {
        let mut ring = Vec::with_capacity(sectors as usize + 2);
        ring.push([0.0, 0.0, 1.0]);
        ring.push([0.0, 0.0, -1.0]);
        let step = std::f32::consts::TAU / sectors as f32;
        for index in 0..sectors {
            let angle = step * index as f32 + 0.25 * std::f32::consts::PI;
            ring.push([angle.cos(), angle.sin(), 0.0]);
        }
        ring
    };
    let mut minimum = [f64::INFINITY; 3];
    let mut maximum = [f64::NEG_INFINITY; 3];
    for vertex in vertices {
        for axis in 0..3 {
            let value = f64::from(vertex[axis]);
            minimum[axis] = minimum[axis].min(value);
            maximum[axis] = maximum[axis].max(value);
        }
    }
    (minimum, maximum)
}
