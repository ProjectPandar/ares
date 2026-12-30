//! Pure-Rust CAD B-rep tessellation types and conversion backing STEP import
//! (`OrcaSlicer/src/libslic3r/Format/STEP.{hpp,cpp}`).

mod assembly;
mod subset;
mod tessellate;

use cadmpeg_ir::CadIr;

use crate::Error;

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
    pub fn validate(&self) -> Result<(), Error> {
        if !self.linear_deflection.is_finite() || self.linear_deflection <= 0.0 {
            return Err(Error::Invalid(format!(
                "linear_deflection must be finite and positive, got {}",
                self.linear_deflection
            )));
        }
        if !self.angle_deflection.is_finite() || self.angle_deflection <= 0.0 {
            return Err(Error::Invalid(format!(
                "angle_deflection must be finite and positive, got {}",
                self.angle_deflection
            )));
        }
        Ok(())
    }
}

/// One tessellated solid/shell volume extracted from a CAD document.
#[derive(Clone, Debug)]
pub struct NamedMesh {
    pub name: String,
    pub triangles: Vec<[[f64; 3]; 3]>,
}

/// Converts a decoded `CadIr` into non-empty named triangle volumes.
pub(crate) fn ir_to_named_meshes(
    ir: &CadIr,
    options: CadImportOptions,
    normalize_name: impl Fn(&str) -> Option<String>,
) -> Result<Vec<NamedMesh>, Error> {
    options.validate()?;
    let volumes = assembly::extract_named_meshes(ir, options, &normalize_name)?;
    if volumes.is_empty() {
        return Err(Error::Invalid(
            "Meshing of a model file failed or no valid shape.".to_owned(),
        ));
    }
    Ok(volumes)
}

pub(crate) fn count_ir_triangles(
    ir: &CadIr,
    options: CadImportOptions,
    normalize_name: impl Fn(&str) -> Option<String>,
) -> Result<usize, Error> {
    let meshes = ir_to_named_meshes(ir, options, normalize_name)?;
    Ok(meshes.iter().map(|mesh| mesh.triangles.len()).sum())
}
