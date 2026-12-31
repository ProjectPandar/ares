//! The Mesh Boolean gizmo action (`GLGizmoMeshBoolean::generate_new_volume`,
//! `GLGizmoMeshBoolean.cpp:470-536`).

use super::super::PlaterSession;
use crate::SliceError;

/// The original warning shown when a boolean result is empty or the engine fails.
pub const MESH_BOOLEAN_WARNING: &str = "Unable to perform boolean operation on selected parts";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshBooleanOperation {
    Union,
    Difference,
    Intersection,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeshBooleanRequest {
    pub object: usize,
    pub source: usize,
    pub tool: usize,
    pub operation: MeshBooleanOperation,
    pub delete_input: bool,
    pub keep_painting: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshBooleanOutcome {
    Applied {
        new_volume: usize,
        new_volume_id: u32,
    },
    Failed {
        warning: &'static str,
    },
}

impl PlaterSession {
    pub fn mesh_boolean(
        &mut self,
        _request: MeshBooleanRequest,
    ) -> Result<MeshBooleanOutcome, SliceError> {
        Err(SliceError::InvalidInput(
            "mesh boolean is not implemented".to_owned(),
        ))
    }
}
