//! `CutUtils.cpp::perform_with_groove` for one centered groove.

use super::{
    CutMesh, CutPart, Point3d, ProjectInstance, ProjectObject, ProjectVolume, Transform3d,
    center_vertices, cut_mesh, cut_vertex, placed_min_z,
};
use crate::{CutGroove, SliceError, geometry::compute_rotation_scaling};

mod admission;

impl ProjectObject {
    pub(super) fn cut_groove(
        &self,
        instance: &ProjectInstance,
        volume: &ProjectVolume,
        (frame, groove): (Transform3d, CutGroove),
        (object_id, volume_id, label): (u32, u32, u32),
    ) -> Result<Vec<Self>, SliceError> {
        let source_transform = instance
            .transform()
            .without_translation()
            .then(volume.transform);
        let center = frame.transform_point(Point3d::new(0.0, 0.0, 0.0));
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        for &point in volume.mesh.vertices() {
            let point = source_transform.transform_point(point);
            for (i, coordinate) in [point.x, point.y, point.z].into_iter().enumerate() {
                min[i] = min[i].min(coordinate);
                max[i] = max[i].max(coordinate);
            }
        }
        if [center.x, center.y]
            .into_iter()
            .enumerate()
            .any(|(i, value)| (value - (min[i] + max[i]) * 0.5).abs() > 1e-6)
        {
            return Err(SliceError::InvalidInput(
                "a Dovetail cut must be centered in XY".into(),
            ));
        }

        let extent = std::array::from_fn(|i| max[i] - min[i]);
        groove.validate_tolerances(extent)?;
        let source = Piece {
            mesh: CutMesh {
                vertices: volume
                    .mesh
                    .vertices()
                    .iter()
                    .map(|v| [v.x as f32, v.y as f32, v.z as f32])
                    .collect(),
                triangles: volume.mesh.triangles().to_vec(),
            },
            transform: source_transform,
        };
        let radius = (0.5
            * extent
                .into_iter()
                .map(|size| size.powi(2))
                .sum::<f64>()
                .sqrt()) as f32;
        if !admission::lines_hit(&source.mesh, source_transform, frame, radius, groove) {
            return Err(SliceError::InvalidInput(
                "Dovetail groove lines must intersect the selected solid".into(),
            ));
        }
        let depth = groove.depth as f32;
        let width = groove.width as f32;
        let flap_angle = groove.flap_angle_radians();
        let groove_angle = f64::from(groove.groove_angle_radians());
        let depth_tolerance = f64::from(groove.depth_tolerance as f32);
        let width_tolerance = f64::from(groove.width_tolerance as f32);
        let half_depth = 0.5 * f64::from(depth);
        let side_shift = 0.5 * f64::from(width + depth / flap_angle.tan());
        let shifted = |x, z| Point3d::new(center.x + x, center.y, center.z + z);
        let at_z = |z| Plane::horizontal(shifted(0.0, z));
        let side = |sign: f64| flap_rotation(sign * f64::from(flap_angle), sign * groove_angle);
        let left_rotation = side(-1.0);
        let right_rotation = side(1.0);
        let left = |shift: f64| Plane::new(shifted(-shift, 0.0), left_rotation);
        let right = |shift| Plane::new(shifted(shift, 0.0), right_rotation);

        let [upper_shoulder, below] = source.split(at_z(half_depth))?;
        let [strip, lower_shoulder] = below.split(at_z(-half_depth))?;
        let [left_flap, strip] = strip.split(left(side_shift))?;
        let [right_flap, strip] = strip.split(right(side_shift))?;
        let tongue = strip.trim(at_z(-half_depth + depth_tolerance), TrimSide::Upper)?;
        let side_tolerance = side_shift - 0.5 * width_tolerance;
        let tongue = tongue.trim(left(side_tolerance), TrimSide::Lower)?;
        let tongue = tongue.trim(right(side_tolerance), TrimSide::Lower)?;

        let halves = [
            merge([upper_shoulder, tongue]),
            merge([lower_shoulder, left_flap, right_flap]),
        ];
        Ok(halves
            .into_iter()
            .enumerate()
            .map(|(side, mesh)| {
                let side = side as u32;
                let suffix = if side == 0 { "_A" } else { "_B" };
                let name = format!("{}{suffix}", self.name);
                // The final merged solid gets the result object's name and fresh volume config.
                let mut part = CutPart::centered(
                    mesh,
                    volume_id + side,
                    &volume.source_model_path,
                    (name.clone(), volume.volume_type, Default::default()),
                );
                // Deleting the last unmerged volume folds the remaining component's
                // translation into the instance (`ModelObject::delete_volume`).
                let center = part
                    .volume
                    .transform
                    .transform_point(Point3d::new(0.0, 0.0, 0.0));
                let rotation = Transform3d::IDENTITY;
                part.volume
                    .set_transform_and_preparation(Transform3d::IDENTITY);
                let min_z = placed_min_z(&part.volume, rotation);
                let mut result = self.cut_object(
                    instance,
                    vec![part.volume],
                    (object_id + side, label + side),
                    (rotation, min_z),
                );
                let offset = Point3d::new(center.x, center.y, 0.0);
                for instance in result
                    .instances
                    .iter_mut()
                    .chain(&mut result.import_instances)
                {
                    instance.transform = instance.transform.pretranslated(offset);
                }
                result.name = name;
                result
            })
            .collect())
    }
}

struct Plane {
    forward: Transform3d,
    inverse: Transform3d,
}

impl Plane {
    fn horizontal(center: Point3d) -> Self {
        Self {
            forward: Transform3d::IDENTITY.pretranslated(center),
            inverse: Transform3d::IDENTITY
                .pretranslated(Point3d::new(-center.x, -center.y, -center.z)),
        }
    }

    fn new(center: Point3d, linear: [[f64; 3]; 3]) -> Self {
        let transform = |[a, b, c]: [[f64; 3]; 3]| {
            Transform3d::from_rows([
                [a[0], a[1], a[2], 0.0],
                [b[0], b[1], b[2], 0.0],
                [c[0], c[1], c[2], 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ])
        };
        // CutUtils.cpp::process_volume_cut inverts the extracted rotation, not the raw affine.
        let (rotation, _) = compute_rotation_scaling(linear);
        Self {
            forward: transform(linear).pretranslated(center),
            inverse: transform(rotation)
                .try_inverse_affine()
                .expect("a Dovetail plane rotation is invertible")
                .translated(Point3d::new(-center.x, -center.y, -center.z)),
        }
    }
}

fn flap_rotation(y_angle: f64, z_angle: f64) -> [[f64; 3]; 3] {
    // Geometry.cpp::rotation_transform multiplies the Z, Y and X axis quaternions.
    let (sy, cy) = (0.5 * y_angle).sin_cos();
    let (sz, cz) = (0.5 * z_angle).sin_cos();
    let [x, y, z, w] = [-sz * sy, cz * sy, sz * cy, cz * cy];
    let [tx, ty, tz] = [2.0 * x, 2.0 * y, 2.0 * z];
    [
        [1.0 - (ty * y + tz * z), ty * x - tz * w, tz * x + ty * w],
        [ty * x + tz * w, 1.0 - (tx * x + tz * z), tz * y - tx * w],
        [tz * x - ty * w, tz * y + tx * w, 1.0 - (tx * x + ty * y)],
    ]
}

// `add_cut_volume` centers each intermediate mesh with a component offset.
struct Piece {
    mesh: CutMesh,
    transform: Transform3d,
}

enum TrimSide {
    Upper,
    Lower,
}

impl Piece {
    fn split(self, plane: Plane) -> Result<[Self; 2], SliceError> {
        let halves = self.split_mesh(&plane)?;
        if halves.iter().any(|half| half.triangles.is_empty()) {
            return Err(SliceError::InvalidInput(
                "the Dovetail subcut must split the solid into nonempty parts".into(),
            ));
        }
        Ok(halves.map(|mesh| Self::from_half(mesh, &plane)))
    }

    fn trim(self, plane: Plane, keep: TrimSide) -> Result<Self, SliceError> {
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

    fn split_mesh(self, plane: &Plane) -> Result<[CutMesh; 2], SliceError> {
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

    fn from_half(mut mesh: CutMesh, plane: &Plane) -> Self {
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

fn transformed(matrix: Transform3d, vertex: [f32; 3]) -> [f32; 3] {
    let [x, y, z] = vertex.map(f64::from);
    cut_vertex(matrix, Point3d::new(x, y, z), true)
}

fn merge<const N: usize>(pieces: [Piece; N]) -> CutMesh {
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
