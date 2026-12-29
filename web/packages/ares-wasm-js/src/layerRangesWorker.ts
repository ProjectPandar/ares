import { type PlaterSession, layerRangeBoundEdit } from "./wasm/ares_wasm.js";
import type { WorkerRequest } from "./protocol.js";
import { sessionFor } from "./platerEdit.js";

/** Stateless bounds rule and the range-add plan query. */
export function handleLayerRangePlan(
  request: Extract<WorkerRequest, { kind: "platerLayerRangePlan" }>,
  sessions: Map<number, PlaterSession>,
): unknown {
  if (request.op === "editLayerRangeBound") {
    const encoded = layerRangeBoundEdit(request.min, request.max, request.side, request.value);
    return encoded === undefined ? null : JSON.parse(encoded);
  }
  return sessionFor(request.sessionId, sessions).canAddLayerRangeAfterCurrent(
    request.object,
    request.minZ,
    request.maxZ,
  );
}
