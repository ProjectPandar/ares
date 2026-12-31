//! The Mesh Boolean gizmo action (`GLGizmoMeshBoolean::generate_new_volume`,
//! `GLGizmoMeshBoolean.cpp:470-536`).

use super::super::PlaterSession;
use crate::geometry::mesh_boolean::BooleanOp;
use crate::{DeleteVolumeOutcome, SliceError};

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
        tool_deletion: Option<DeleteVolumeOutcome>,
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
        let Some(begin) = self.project.mesh_boolean(
            (request.object, request.source, request.tool),
            operation,
            (request.delete_input, request.keep_painting),
        )?
        else {
            return Ok(MeshBooleanOutcome::Failed {
                warning: MESH_BOOLEAN_WARNING,
            });
        };
        let tool_deletion = if begin.delete_tool {
            Some(self.delete_volume(request.object, begin.tool_index)?)
        } else {
            None
        };
        let mut new_id = begin.volume_id;
        if tool_deletion == Some(DeleteVolumeOutcome::Deleted) {
            let object = &self.project.objects()[request.object];
            let index = volume_index_after_deletion(
                object.volumes().len(),
                begin.tool_index,
                begin.volume_index,
            );
            new_id = object.volumes()[index].id();
        }
        let new_volume =
            self.project
                .finish_mesh_boolean(request.object, new_id, begin.was_sinking);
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
            tool_deletion,
        })
    }
}

fn volume_index_after_deletion(len: usize, tool: usize, source: usize) -> usize {
    if len == 1 {
        0
    } else if tool < source {
        source - 1
    } else {
        source
    }
}
