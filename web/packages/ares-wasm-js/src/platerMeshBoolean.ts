import type { MeshBooleanOutcome, MeshBooleanResult } from "./meshBooleanProtocol.js";
import type { PlaterLayout } from "./types.js";
import type { WorkerRequest } from "./protocol.js";
import type { PlaterSession } from "./wasm/ares_wasm.js";
import { dropPlateViewers } from "./workerViewer.js";

/** Applies one mesh boolean and returns its tagged outcome plus the refreshed plater layout. */
export function handlePlaterMeshBoolean(
  request: Extract<WorkerRequest, { kind: "platerMeshBoolean" }>,
  session: PlaterSession,
): MeshBooleanResult {
  const outcome = JSON.parse(session.meshBoolean(JSON.stringify(request.edit))) as MeshBooleanOutcome;
  if (outcome.status === "applied") dropPlateViewers(request.sessionId);
  return { outcome, layout: JSON.parse(session.layout()) as PlaterLayout };
}
