import type { WorkerRequest } from "./protocol.js";
import type { GCodeCheckResult } from "./toolpaths.js";
import type { PlaterSession } from "./wasm/ares_wasm.js";

/** Applies a simplified mesh on the main worker's session and returns the refreshed layout. */
export function handlePlaterSimplify(
  request: Extract<WorkerRequest, { kind: "platerApplySimplifiedMesh" }>,
  active: PlaterSession,
): [unknown, Transferable[]] {
  const paintingRemoved = active.applySimplifiedMesh(
    new Uint32Array([request.object, request.volume]),
    request.vertices,
    request.indices,
    request.keepPainting,
  );
  return [{ paintingRemoved, layout: JSON.parse(active.layout() as string) }, []];
}

/** `GCodeProcessorResult::gcode_check_result` with no conflict, for `sliceStl`. */
export const EMPTY_GCODE_CHECK_RESULT: GCodeCheckResult = {
  errorCode: 0,
  printAreaErrorInfos: {},
  printHeightErrorInfos: {},
  toolpathOutside: false,
  toolHeightOutside: false,
  filamentPrintableConflict: [],
};
