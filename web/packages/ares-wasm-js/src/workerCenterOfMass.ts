import type { CenterOfMassPrepareData } from "./wasm/ares_wasm.js";
import { sessionFor } from "./platerEdit.js";
import { platerCenterOfMass } from "./platerCenterOfMass.js";
import type { WorkerRequest } from "./protocol.js";
import type { PlaterSession } from "./wasm/ares_wasm.js";
import type { PackedCenterOfMassMarkers } from "./centerOfMass.js";

const markers = new Map<number, CenterOfMassPrepareData>();
let nextMarkerId = 0;

function pack(markerId: number, data: CenterOfMassPrepareData): [PackedCenterOfMassMarkers, Transferable[]] {
  const count = data.count;
  const headers = data.takeHeaders();
  const boxes = data.takeBoxes();
  const boxFlags = data.takeBoxFlags();
  const sums = data.takeSums();
  const names = data.takeNames();
  const packed: PackedCenterOfMassMarkers = {
    markerId,
    count,
    headers: headers as Uint32Array<ArrayBuffer>,
    boxes: boxes as Float64Array<ArrayBuffer>,
    boxFlags: boxFlags as Uint8Array<ArrayBuffer>,
    sums: sums as Float64Array<ArrayBuffer>,
    names,
  };
  return [packed, [headers.buffer, boxes.buffer, boxFlags.buffer, sums.buffer]];
}

/** Handles the Prepare center-of-mass requests and keeps their wasm handles for deltas. */
export function handleCenterOfMass(
  request: WorkerRequest,
  sessions: Map<number, PlaterSession>,
): [unknown, Transferable[]] | undefined {
  if (request.kind === "platerCenterOfMass") {
    const data = platerCenterOfMass(sessionFor(request.sessionId, sessions), request.densities);
    const markerId = nextMarkerId++;
    markers.set(markerId, data);
    return pack(markerId, data);
  }
  if (request.kind === "platerCenterOfMassTransform") {
    const base = markers.get(request.markerId);
    if (!base) throw new Error(`center of mass markers ${request.markerId} are not open`);
    const moved = base.transformedInstance(request.object, request.instance, new Float64Array(request.delta));
    const markerId = nextMarkerId++;
    markers.set(markerId, moved);
    return pack(markerId, moved);
  }
  if (request.kind === "platerCenterOfMassFree") {
    markers.get(request.markerId)?.free();
    markers.delete(request.markerId);
    return [undefined, []];
  }
  return undefined;
}
