//! CAD volumes and model/project construction in the engine
//! (`OrcaSlicer/src/libslic3r/Format/STEP.{hpp,cpp}`).

mod mesh_build;

use ares_cad::NamedMesh;

use crate::{InputFormat, Model, Point3, Project, SliceError, Triangle};

pub(crate) fn named_meshes_to_model(format: InputFormat, meshes: Vec<NamedMesh>) -> Model {
    let mut triangles = Vec::new();
    for mesh in meshes {
        triangles.reserve(mesh.triangles.len());
        for tri in mesh.triangles {
            triangles.push(Triangle::new([
                Point3::new(tri[0][0] as f32, tri[0][1] as f32, tri[0][2] as f32),
                Point3::new(tri[1][0] as f32, tri[1][1] as f32, tri[1][2] as f32),
                Point3::new(tri[2][0] as f32, tri[2][1] as f32, tri[2][2] as f32),
            ]));
        }
    }
    Model::new(format, triangles)
}

pub(crate) fn named_meshes_to_project(
    filename: &str,
    meshes: Vec<NamedMesh>,
) -> Result<Project, SliceError> {
    let (volumes, ground_z) = mesh_build::build_volumes(filename, meshes)?;
    Project::from_cad_with_default_settings(filename, volumes, ground_z)
}

pub(crate) fn build_cad_volumes(
    filename: &str,
    meshes: Vec<NamedMesh>,
) -> Result<(Vec<crate::ProjectVolume>, f64), SliceError> {
    mesh_build::build_volumes(filename, meshes)
}
