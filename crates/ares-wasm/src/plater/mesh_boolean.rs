//! Mesh Boolean gizmo action (`GLGizmoMeshBoolean.cpp:388-536`).

use ares_core::{MeshBooleanOperation, MeshBooleanOutcome, MeshBooleanRequest};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MeshBooleanEdit {
    object: u32,
    source: u32,
    tool: u32,
    operation: String,
    delete_input: bool,
    keep_painting: bool,
}

#[wasm_bindgen]
impl PlaterSession {
    /// Runs one gizmo boolean and returns the tagged outcome as JSON:
    /// `{"status":"applied","newVolume":n,"newVolumeId":id}` or
    /// `{"status":"failed","warning":"..."}`.
    #[wasm_bindgen(js_name = meshBoolean)]
    pub fn mesh_boolean(&mut self, edit_json: &str) -> Result<String, JsValue> {
        let edit: MeshBooleanEdit = serde_json::from_str(edit_json).map_err(js_error)?;
        let operation = match edit.operation.as_str() {
            "union" => MeshBooleanOperation::Union,
            "difference" => MeshBooleanOperation::Difference,
            "intersection" => MeshBooleanOperation::Intersection,
            _ => {
                return Err(js_error(format!(
                    "unknown mesh boolean operation {}",
                    edit.operation
                )));
            }
        };
        let outcome = self
            .session
            .mesh_boolean(MeshBooleanRequest {
                object: edit.object as usize,
                source: edit.source as usize,
                tool: edit.tool as usize,
                operation,
                delete_input: edit.delete_input,
                keep_painting: edit.keep_painting,
            })
            .map_err(js_error)?;
        let value = match outcome {
            MeshBooleanOutcome::Applied {
                new_volume,
                new_volume_id,
                tool_deletion,
            } => serde_json::json!({
                "status": "applied",
                "newVolume": new_volume,
                "newVolumeId": new_volume_id,
                "toolDeletion": tool_deletion,
            }),
            MeshBooleanOutcome::Failed { warning } => serde_json::json!({
                "status": "failed",
                "warning": warning,
            }),
        };
        serde_json::to_string(&value).map_err(js_error)
    }
}
