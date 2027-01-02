import type { WorkerRequest } from "./protocol.js";
import type { PlaterSession } from "./wasm/ares_wasm.js";
import { sceneResult } from "./workerScene.js";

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
  const [scene, transfers] = sceneResult(active.scene());
  return [{ paintingRemoved, layout: JSON.parse(active.layout() as string), scene }, transfers];
}
