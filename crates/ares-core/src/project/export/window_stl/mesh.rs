//! Geometry operations of `Plater::export_stl`'s FFF mesh builder
//! (`Plater.cpp:20198-20240`).

use crate::SliceError;
use crate::project::domain::split::raw_split_mesh;
use crate::project::export_stl::write_binary;
use crate::project::{
    Point3d, PreciseSeamType, ProjectObject, ProjectVolume, ProjectVolumeType, Transform3d,
};

pub(super) const BOOLEAN_NOTICE: &str =
    "Unable to perform boolean operation on model meshes. Only positive parts will be exported.";

#[derive(Default)]
pub(super) struct Mesh {
    pub(super) vertices: Vec<[f32; 3]>,
    pub(super) faces: Vec<[usize; 3]>,
}

impl Mesh {
    pub(super) fn new() -> Self {
        Self::default()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.faces.is_empty()
    }

    fn from_volume(mesh: &crate::project::ProjectMesh) -> Self {
        let vertices = mesh
            .vertices()
            .iter()
            .map(|v| [v.x as f32, v.y as f32, v.z as f32])
            .collect();
        let faces = mesh
            .triangles()
            .iter()
            .map(|face| [face[0] as usize, face[1] as usize, face[2] as usize])
            .collect();
        Self { vertices, faces }
    }

    pub(super) fn merge(&mut self, mut other: Mesh) {
        let base = self.vertices.len();
        self.vertices.append(&mut other.vertices);
        self.faces.extend(
            other
                .faces
                .into_iter()
                .map(|face| [face[0] + base, face[1] + base, face[2] + base]),
        );
    }

    /// `its_transform` with `Transform3f`: matrix entries are cast to binary32,
    /// vertices are multiplied in binary32, and a negative determinant swaps
    /// indices 0 and 1 (`stl.h:362-370`).
    pub(super) fn transform_float(&mut self, transform: Transform3d) {
        let m = transform.as_matrix();
        let rows: [[f32; 4]; 3] =
            std::array::from_fn(|row| std::array::from_fn(|column| m[row][column] as f32));
        for vertex in &mut self.vertices {
            let p = *vertex;
            let linear = [
                rows[0][0] * p[0] + rows[0][1] * p[1] + rows[0][2] * p[2],
                rows[1][0] * p[0] + rows[1][1] * p[1] + rows[1][2] * p[2],
                rows[2][0] * p[0] + rows[2][1] * p[1] + rows[2][2] * p[2],
            ];
            *vertex = [
                linear[0] + rows[0][3],
                linear[1] + rows[1][3],
                linear[2] + rows[2][3],
            ];
        }
        if float_determinant(&rows) < 0.0 {
            for face in &mut self.faces {
                face.swap(0, 1);
            }
        }
    }

    /// `TriangleMesh::transform(const Transform3d&, true)` (`TriangleMesh.cpp:352-363`):
    /// double-precision transform cast back to binary32, then
    /// `its_flip_triangles` swaps indices 1 and 2 when left-handed.
    pub(super) fn transform_double(&mut self, transform: Transform3d) {
        for vertex in &mut self.vertices {
            let point = Point3d::new(
                f64::from(vertex[0]),
                f64::from(vertex[1]),
                f64::from(vertex[2]),
            );
            let out = transform.transform_point(point);
            *vertex = [out.x as f32, out.y as f32, out.z as f32];
        }
        if transform.linear_determinant() < 0.0 {
            for face in &mut self.faces {
                face.swap(1, 2);
            }
        }
    }

    pub(super) fn translate(&mut self, displacement: [f32; 3]) {
        if displacement != [0.0; 3] {
            for vertex in &mut self.vertices {
                vertex[0] += displacement[0];
                vertex[1] += displacement[1];
                vertex[2] += displacement[2];
            }
        }
    }

    pub(super) fn to_binary_stl(&self) -> Result<Vec<u8>, SliceError> {
        write_binary(&self.vertices, &self.faces)
    }
}

fn float_determinant(rows: &[[f32; 4]; 3]) -> f64 {
    let a = f64::from(rows[0][0]);
    let b = f64::from(rows[0][1]);
    let c = f64::from(rows[0][2]);
    let d = f64::from(rows[1][0]);
    let e = f64::from(rows[1][1]);
    let f = f64::from(rows[1][2]);
    let g = f64::from(rows[2][0]);
    let h = f64::from(rows[2][1]);
    let i = f64::from(rows[2][2]);
    a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g)
}

/// `ModelObject::sort_volumes(true)` (`Model.cpp:1527-1565`) is a stable
/// sort; integer keys reproduce its type ordering and precise-seam grouping.
fn volume_sort_key(volume: &ProjectVolume) -> u8 {
    if let Some(seam) = volume.precise_seam() {
        return match seam {
            PreciseSeamType::Center | PreciseSeamType::Left | PreciseSeamType::Right => 5,
            PreciseSeamType::Enforced | PreciseSeamType::Blocked | PreciseSeamType::Neutral => 8,
        };
    }
    match volume.volume_type() {
        ProjectVolumeType::ModelPart => 0,
        ProjectVolumeType::NegativeVolume => 1,
        ProjectVolumeType::ParameterModifier => 2,
        ProjectVolumeType::SupportBlocker => 3,
        ProjectVolumeType::SupportEnforcer => 4,
    }
}

fn sorted_volume_indices(object: &ProjectObject) -> Vec<usize> {
    let mut indices = (0..object.volumes().len()).collect::<Vec<_>>();
    indices.sort_by_key(|&index| volume_sort_key(&object.volumes()[index]));
    indices
}

fn is_positive(volume: &ProjectVolume) -> bool {
    volume.volume_type() == ProjectVolumeType::ModelPart
}

fn is_negative(volume: &ProjectVolume) -> bool {
    volume.volume_type() == ProjectVolumeType::NegativeVolume
}

/// `csg::model_to_csgmesh` + `csg::csgmesh_merge_positive_parts` for an
/// all-positive object: `its_split` pieces and whole volumes are transformed
/// as `Transform3f` and merged in sorted volume order.
fn positive_mesh(object: &ProjectObject, order: &[usize], split: bool) -> Result<Mesh, SliceError> {
    let mut mesh = Mesh::new();
    for &index in order {
        let volume = &object.volumes()[index];
        if !is_positive(volume) {
            continue;
        }
        let transform = object.volumes()[index].transform();
        if split && volume.is_splittable() {
            for piece in raw_split_mesh(volume.mesh())? {
                let mut part = Mesh::from_volume(&piece);
                part.transform_float(transform);
                mesh.merge(part);
            }
        } else {
            let mut part = Mesh::from_volume(volume.mesh());
            part.transform_float(transform);
            mesh.merge(part);
        }
    }
    Ok(mesh)
}

/// Upstream fallback when the CSG result is empty / fails: every model-part
/// volume is transformed by its volume matrix in double precision and merged.
fn fallback_positive_mesh(object: &ProjectObject, order: &[usize]) -> Mesh {
    let mut mesh = Mesh::new();
    for &index in order {
        let volume = &object.volumes()[index];
        if !is_positive(volume) {
            continue;
        }
        let mut part = Mesh::from_volume(volume.mesh());
        part.transform_double(object.volumes()[index].transform());
        mesh.merge(part);
    }
    mesh
}

pub(super) enum InstanceSelection {
    All,
    One(usize),
}

/// `mesh_to_export_fff_no_boolean` (`Plater.cpp:20198-20240`) restricted to
/// the documented policy: objects containing negative volumes use the
/// upstream positive-parts fallback and exact notice (CGAL subtraction is
/// deferred until the mesh Boolean tool).
pub(super) fn mesh_to_export(
    object: &ProjectObject,
    selection: InstanceSelection,
    notices: &mut Vec<String>,
) -> Result<Mesh, SliceError> {
    let order = sorted_volume_indices(object);
    let all_positive = !order
        .iter()
        .any(|&index| is_negative(&object.volumes()[index]));
    let mut mesh = if all_positive {
        positive_mesh(object, &order, true)?
    } else {
        Mesh::new()
    };
    if mesh.is_empty() {
        notices.push(BOOLEAN_NOTICE.to_owned());
        mesh = fallback_positive_mesh(object, &order);
    }
    match selection {
        InstanceSelection::All => {
            let source = mesh;
            let mut merged = Mesh::new();
            for instance in 0..object.instances().len() {
                let mut copy = Mesh {
                    vertices: source.vertices.clone(),
                    faces: source.faces.clone(),
                };
                copy.transform_double(object.instances()[instance].transform());
                merged.merge(copy);
            }
            mesh = merged;
        }
        InstanceSelection::One(instance) => {
            if instance < object.instances().len() {
                mesh.transform_double(object.instances()[instance].transform());
            }
        }
    }
    Ok(mesh)
}

pub(super) fn negative_instances(origin: Point3d) -> [f32; 3] {
    [-(origin.x as f32), -(origin.y as f32), -(origin.z as f32)]
}
