//! Pure-Rust CAD B-rep tessellation and `Project` construction layer
//! backing STEP import (`OrcaSlicer/src/libslic3r/Format/STEP.{hpp,cpp}`).

mod assembly;
mod mesh_build;
mod subset;
mod tessellate;

use cadmpeg_ir::CadIr;

use crate::{InputFormat, Model, Point3, Project, SliceError, Triangle};

/// Deflection and compound-splitting options matching
/// `OrcaSlicer/src/libslic3r/Format/STEP.hpp:57-61`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CadImportOptions {
    /// Maximum chordal deflection in mm (`STEP.hpp:59`, default `0.003`).
    pub linear_deflection: f64,
    /// Maximum angular deflection in radians (`STEP.hpp:60`, default `0.5`).
    pub angle_deflection: f64,
    /// Split multi-solid / multi-shell compounds into separate volumes
    /// (`STEP.hpp:61`, default `false`).
    pub split_compound: bool,
}

impl Default for CadImportOptions {
    fn default() -> Self {
        Self {
            linear_deflection: 0.003,
            angle_deflection: 0.5,
            split_compound: false,
        }
    }
}

impl CadImportOptions {
    pub(crate) fn validate(&self) -> Result<(), SliceError> {
        if !self.linear_deflection.is_finite() || self.linear_deflection <= 0.0 {
            return Err(SliceError::InvalidInput(format!(
                "linear_deflection must be finite and positive, got {}",
                self.linear_deflection
            )));
        }
        if !self.angle_deflection.is_finite() || self.angle_deflection <= 0.0 {
            return Err(SliceError::InvalidInput(format!(
                "angle_deflection must be finite and positive, got {}",
                self.angle_deflection
            )));
        }
        Ok(())
    }
}

/// One tessellated solid/shell volume extracted from a CAD document.
pub(crate) struct NamedMesh {
    pub(crate) name: String,
    pub(crate) triangles: Vec<[[f64; 3]; 3]>,
}

/// Converts a decoded `CadIr` into non-empty named triangle volumes.
pub(crate) fn ir_to_named_meshes(
    ir: &CadIr,
    options: CadImportOptions,
    normalize_name: impl Fn(&str) -> Option<String>,
) -> Result<Vec<NamedMesh>, SliceError> {
    options.validate()?;
    let volumes = assembly::extract_named_meshes(ir, options, &normalize_name)?;
    if volumes.is_empty() {
        return Err(SliceError::InvalidInput(
            "Meshing of a model file failed or no valid shape.".to_owned(),
        ));
    }
    Ok(volumes)
}

pub(crate) fn count_ir_triangles(
    ir: &CadIr,
    options: CadImportOptions,
    normalize_name: impl Fn(&str) -> Option<String>,
) -> Result<usize, SliceError> {
    let meshes = ir_to_named_meshes(ir, options, normalize_name)?;
    Ok(meshes.iter().map(|mesh| mesh.triangles.len()).sum())
}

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
