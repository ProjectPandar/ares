//! Shared Dovetail plane splitting primitives (`CutUtils.cpp::perform_with_groove`).

use super::{CutMesh, Point3d, Transform3d, center_vertices, cut_mesh, cut_vertex};
use crate::{CutGroove, SliceError, plater::transformation};

pub(super) struct Plane {
    pub(super) forward: Transform3d,
    pub(super) inverse: Transform3d,
}

impl Plane {
    pub(super) fn new(forward: Transform3d) -> Self {
        let [x, y, z] = [0, 1, 2].map(|i| -forward.as_matrix()[i][3]);
        Self {
            forward,
            inverse: inverse_rotation(forward).translated(Point3d::new(x, y, z)),
        }
    }
}

// CutUtils.cpp::process_volume_cut inverts the extracted rotation, not the raw affine.
pub(super) fn inverse_rotation(frame: Transform3d) -> Transform3d {
    transformation::rotation_matrix(frame)
        .try_inverse_affine()
        .expect("a Dovetail plane rotation is invertible")
}

pub(super) fn calculate_groove_width(groove: CutGroove, radius: f32) -> f32 {
    let flap_width = groove.depth as f32 / groove.flap_angle_radians().sin();
    let total_flap_width = 2.0 * flap_width * groove.flap_angle_radians().cos();
    let slot_neck_half_width = 0.5 * groove.width as f32;
    let slot_mouth_half_width = 0.5 * (groove.width as f32 + total_flap_width);
    let plane_half_height = 0.5 * (1.5 * (1.5 * radius));
    let flap_taper_offset = plane_half_height * groove.groove_angle_radians().tan();
    let slot_outer_x_max =
        (slot_mouth_half_width + flap_taper_offset).max(slot_neck_half_width + flap_taper_offset);
    2.0 * slot_outer_x_max
}

pub(super) fn flap_rotation(y_angle: f64, z_angle: f64) -> Transform3d {
    // Geometry.cpp::rotation_transform multiplies the Z, Y and X axis quaternions.
    let (sy, cy) = (0.5 * y_angle).sin_cos();
    let (sz, cz) = (0.5 * z_angle).sin_cos();
    let [x, y, z, w] = [-sz * sy, cz * sy, sz * cy, cz * cy];
    let [tx, ty, tz] = [2.0 * x, 2.0 * y, 2.0 * z];
    Transform3d::from_rows([
        [
            1.0 - (ty * y + tz * z),
            ty * x - tz * w,
            tz * x + ty * w,
            0.0,
        ],
        [
            ty * x + tz * w,
            1.0 - (tx * x + tz * z),
            tz * y - tx * w,
            0.0,
        ],
        [
            tz * x - ty * w,
            tz * y + tx * w,
            1.0 - (tx * x + ty * y),
            0.0,
        ],
        [0.0, 0.0, 0.0, 1.0],
    ])
}

// `add_cut_volume` centers each intermediate mesh with a component offset.
pub(super) struct Piece {
    pub(super) mesh: CutMesh,
    pub(super) transform: Transform3d,
}

impl Clone for Piece {
    fn clone(&self) -> Self {
        Self {
            mesh: CutMesh {
                vertices: self.mesh.vertices.clone(),
                triangles: self.mesh.triangles.clone(),
            },
            transform: self.transform,
        }
    }
}

pub(super) enum TrimSide {
    Upper,
    Lower,
}

impl Piece {
    pub(super) fn split(self, plane: Plane) -> Result<[Self; 2], SliceError> {
        let halves = self.split_mesh(&plane)?;
        if halves.iter().any(|half| half.triangles.is_empty()) {
            return Err(SliceError::InvalidInput(
                "the Dovetail subcut must split the solid into nonempty parts".into(),
            ));
        }
        Ok(halves.map(|mesh| Self::from_half(mesh, &plane)))
    }

    pub(super) fn trim(self, plane: Plane, keep: TrimSide) -> Result<Self, SliceError> {
        let [upper, lower] = self.split_mesh(&plane)?;
        let retained = match keep {
            TrimSide::Upper => upper,
            TrimSide::Lower => lower,
        };
        if retained.triangles.is_empty() {
            return Err(SliceError::InvalidInput(
                "a Dovetail trim must retain part of the tongue".into(),
            ));
        }
        Ok(Self::from_half(retained, &plane))
    }

    pub(super) fn split_mesh(self, plane: &Plane) -> Result<[CutMesh; 2], SliceError> {
        let to_cut = plane.inverse.then(self.transform);
        let vertices = self
            .mesh
            .vertices
            .into_iter()
            .map(|vertex| transformed(to_cut, vertex))
            .collect();
        let mut triangles = self.mesh.triangles;
        if to_cut.linear_determinant() < 0.0 {
            for triangle in &mut triangles {
                triangle.swap(1, 2);
            }
        }
        cut_mesh(vertices, &triangles, 0.0)
    }

    pub(super) fn from_half(mut mesh: CutMesh, plane: &Plane) -> Self {
        for vertex in &mut mesh.vertices {
            *vertex = transformed(plane.forward, *vertex);
        }
        let (center, _) = center_vertices(&mut mesh.vertices);
        Self {
            mesh,
            transform: Transform3d::IDENTITY.pretranslated(center),
        }
    }
}

pub(super) fn transformed(matrix: Transform3d, vertex: [f32; 3]) -> [f32; 3] {
    let [x, y, z] = vertex.map(f64::from);
    cut_vertex(matrix, Point3d::new(x, y, z))
}

pub(super) fn merge(pieces: impl IntoIterator<Item = Piece>) -> CutMesh {
    let mut mesh = CutMesh::default();
    for Piece {
        mesh: piece,
        transform,
    } in pieces
    {
        let start = mesh.vertices.len() as u32;
        mesh.vertices.extend(
            piece
                .vertices
                .into_iter()
                .map(|v| transformed(transform, v)),
        );
        mesh.triangles.extend(
            piece
                .triangles
                .into_iter()
                .map(|triangle| triangle.map(|index| index + start)),
        );
    }
    mesh
}
