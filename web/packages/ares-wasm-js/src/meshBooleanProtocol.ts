import type { DeleteVolumeRefusal } from "./clipboardProtocol.js";
import type { PlaterLayout } from "./types.js";

export type MeshBooleanOperation = "union" | "difference" | "intersection";

/** One `GLGizmoMeshBoolean` operation (`GLGizmoMeshBoolean.cpp:388-536`). */
export interface PlaterMeshBooleanEdit {
  object: number;
  source: number;
  tool: number;
  operation: MeshBooleanOperation;
  deleteInput: boolean;
  keepPainting: boolean;
}

/** The tool deletion outcome carried by an applied boolean (`delete_volume`). */
export type MeshBooleanToolDeletion = "deleted" | DeleteVolumeRefusal;

/** The boolean answer: the new part (and tool deletion), or the warning when nothing changed. */
export type MeshBooleanOutcome =
  | {
      status: "applied";
      newVolume: number;
      newVolumeId: number;
      toolDeletion: MeshBooleanToolDeletion | null;
    }
  | { status: "failed"; warning: string };

export interface MeshBooleanResult {
  outcome: MeshBooleanOutcome;
  layout: PlaterLayout;
}

export type PlaterMeshBooleanRequest = {
  id: number;
  kind: "platerMeshBoolean";
  sessionId: number;
  edit: PlaterMeshBooleanEdit;
};
