//! `MassProperties` and `its_mass_properties` (`TriangleMesh.hpp:330-341`,
//! `TriangleMesh.cpp:1508-1535`).

use crate::{Point3d, Transform3d};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MassProperties {
    pub mass: f64,
    pub volume: f64,
    pub center: [f64; 3],
    pub spread: [[f64; 3]; 3],
}

fn mul_mat3(left: [[f64; 3]; 3], right: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    std::array::from_fn(|row| {
        std::array::from_fn(|column| {
            (left[row][0] * right[0][column] + left[row][1] * right[1][column])
                + left[row][2] * right[2][column]
        })
    })
}

impl MassProperties {
    /// `MassProperties::transformed` (`TriangleMesh.cpp:1508-1516`).
    pub fn transformed(&self, trafo: Transform3d) -> Self {
        let matrix = trafo.as_matrix();
        let linear: [[f64; 3]; 3] =
            std::array::from_fn(|row| std::array::from_fn(|column| matrix[row][column]));
        let transpose: [[f64; 3]; 3] =
            std::array::from_fn(|row| std::array::from_fn(|column| linear[column][row]));
        let scale = trafo.linear_determinant().abs();
        let center =
            trafo.transform_point(Point3d::new(self.center[0], self.center[1], self.center[2]));
        Self {
            mass: self.mass * scale,
            volume: self.volume * scale,
            center: [center.x, center.y, center.z],
            spread: mul_mat3(mul_mat3(linear, self.spread), transpose),
        }
    }
}

/// `its_mass_properties` (`TriangleMesh.cpp:1518-1535`): signed tetrahedra
/// fanned from the mesh's first vertex.
pub fn its_mass_properties(vertices: &[[f32; 3]], triangles: &[[u32; 3]]) -> MassProperties {
    if triangles.is_empty() {
        return MassProperties::default();
    }
    let p0 = vertices[0].map(f64::from);
    let mut volume6 = 0.0;
    let mut moment24 = [0.0; 3];
    let mut second120 = [[0.0; 3]; 3];
    for triangle in triangles {
        let a: [f64; 3] =
            std::array::from_fn(|axis| f64::from(vertices[triangle[0] as usize][axis]) - p0[axis]);
        let b: [f64; 3] =
            std::array::from_fn(|axis| f64::from(vertices[triangle[1] as usize][axis]) - p0[axis]);
        let c: [f64; 3] =
            std::array::from_fn(|axis| f64::from(vertices[triangle[2] as usize][axis]) - p0[axis]);
        let s: [f64; 3] = std::array::from_fn(|axis| (a[axis] + b[axis]) + c[axis]);
        let cross = [
            b[1] * c[2] - b[2] * c[1],
            b[2] * c[0] - b[0] * c[2],
            b[0] * c[1] - b[1] * c[0],
        ];
        let v = a[0] * cross[0] + a[1] * cross[1] + a[2] * cross[2];
        volume6 += v;
        for axis in 0..3 {
            moment24[axis] += v * s[axis];
        }
        for row in 0..3 {
            for column in 0..3 {
                second120[row][column] += v
                    * (((a[row] * a[column] + b[row] * b[column]) + c[row] * c[column])
                        + s[row] * s[column]);
            }
        }
    }
    if volume6 == 0.0 {
        return MassProperties::default();
    }
    let center: [f64; 3] = std::array::from_fn(|axis| moment24[axis] / (4.0 * volume6));
    let volume = volume6.abs() / 6.0;
    let spread = std::array::from_fn(|row| {
        std::array::from_fn(|column| {
            second120[row][column] / (20.0 * volume6) - center[row] * center[column]
        })
    });
    MassProperties {
        mass: volume,
        volume,
        center: [p0[0] + center[0], p0[1] + center[1], p0[2] + center[2]],
        spread,
    }
}

pub(super) fn mesh_mass_properties(vertices: &[Point3d], triangles: &[[u32; 3]]) -> MassProperties {
    let vertices: Vec<[f32; 3]> = vertices
        .iter()
        .map(|point| [point.x as f32, point.y as f32, point.z as f32])
        .collect();
    its_mass_properties(&vertices, triangles)
}

pub(super) fn center_outer(center: [f64; 3]) -> [[f64; 3]; 3] {
    std::array::from_fn(|row| std::array::from_fn(|column| center[row] * center[column]))
}
