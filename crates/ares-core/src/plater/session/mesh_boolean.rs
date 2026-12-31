//! The Mesh Boolean gizmo action (`GLGizmoMeshBoolean::generate_new_volume`,
//! `GLGizmoMeshBoolean.cpp:470-536`).

use super::super::PlaterSession;
use crate::SliceError;
use crate::geometry::mesh_boolean::BooleanOp;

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
        request: MeshBooleanRequest,
    ) -> Result<MeshBooleanOutcome, SliceError> {
        let object = self.project.objects().get(request.object).ok_or_else(|| {
            SliceError::InvalidInput(format!("there is no object {}", request.object))
        })?;
        if object.instances().len() != 1 {
            return Err(SliceError::InvalidInput(
                "mesh boolean needs one object with one instance".to_owned(),
            ));
        }
        if object.volumes().len() < 2 {
            return Err(SliceError::InvalidInput(
                "mesh boolean needs at least two parts".to_owned(),
            ));
        }
        if request.source >= object.volumes().len() || request.tool >= object.volumes().len() {
            return Err(SliceError::InvalidInput(
                "there is no such part for mesh boolean".to_owned(),
            ));
        }
        if request.source == request.tool {
            return Err(SliceError::InvalidInput(
                "the source and tool parts must differ".to_owned(),
            ));
        }
        let operation = match request.operation {
            MeshBooleanOperation::Union => BooleanOp::Union,
            MeshBooleanOperation::Difference => BooleanOp::Difference,
            MeshBooleanOperation::Intersection => BooleanOp::Intersection,
        };
        let Some(new_volume) = self.project.mesh_boolean(
            (request.object, request.source, request.tool),
            operation,
            (request.delete_input, request.keep_painting),
        )?
        else {
            return Ok(MeshBooleanOutcome::Failed {
                warning: MESH_BOOLEAN_WARNING,
            });
        };
        let object_id = self.project.objects()[request.object].id();
        let new_volume_id = self.project.objects()[request.object].volumes()[new_volume].id();
        self.paint_edits.retain(|(id, _, _), _| *id != object_id);
        if !self.split_objects.contains(&object_id) {
            self.split_objects.push(object_id);
        }
        for instance in 0..self.project.objects()[request.object].instances().len() {
            self.notify_instance_update((request.object, instance), false);
        }
        Ok(MeshBooleanOutcome::Applied {
            new_volume,
            new_volume_id,
        })
    }
}
