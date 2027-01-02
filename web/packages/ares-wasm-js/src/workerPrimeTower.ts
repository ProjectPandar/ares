import type { WorkerRequest } from "./protocol.js";
import { sessionFor } from "./platerEdit.js";
import type { PlaterSession } from "./wasm/ares_wasm.js";

/** Prime tower previews with option overrides when the request carries them. */
export function primeTowerPreviewsResult(
  request: Extract<WorkerRequest, { kind: "platerPrimeTowerPreviews" }>,
  sessions: Map<number, PlaterSession>,
): [unknown, Transferable[]] {
  const active = sessionFor(request.sessionId, sessions);
  return [
    request.overrides === undefined
      ? active.primeTowerPreviews()
      : active.primeTowerPreviewsWithOverrides(request.overrides),
    [],
  ];
}

/** Where the dragged tower stops, clamped by the original rule. */
export function clampPrimeTowerResult(
  request: Extract<WorkerRequest, { kind: "platerClampPrimeTower" }>,
  sessions: Map<number, PlaterSession>,
): [unknown, Transferable[]] {
  const active = sessionFor(request.sessionId, sessions);
  return [
    active.clampPrimeTower(request.plate, new Float64Array(request.bounds.flat()), new Float64Array(request.position)),
    [],
  ];
}
