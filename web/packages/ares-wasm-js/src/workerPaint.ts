import type { PaintToolChannel } from "./textureDisplacementProtocol.js";
import type { PaintedFacets, PaintStepResult } from "./platerPaint.js";
import type { PlaterSession } from "./wasm/ares_wasm.js";
import type { WorkerRequest } from "./protocol.js";
import { sessionFor } from "./platerEdit.js";

/** A model part's painted leaves, their arrays transferred. */
export function paintedFacets(
  session: PlaterSession,
  object: number,
  volume: number,
  channel: PaintToolChannel,
  slot?: number,
): [PaintedFacets, Transferable[]] {
  const data = session.paintedFacets(object, volume, channel, slot);
  const facets = { timestamp: data.timestamp, counts: data.takeCounts(), positions: data.takePositions() };
  data.free();
  return [facets, [facets.counts.buffer, facets.positions.buffer]];
}

/** A paint step's leaves for every touched part, their arrays transferred. */
export function paintStep(
  session: PlaterSession,
  object: number,
  volume: number,
  channel: PaintToolChannel,
  press: string,
): [PaintStepResult[], Transferable[]] {
  const data = session.paintFacets(object, volume, channel, press);
  const steps: PaintStepResult[] = [];
  const transfer: Transferable[] = [];
  for (let index = 0; index < data.len(); index += 1) {
    const part = data.takeStep(index);
    const step = {
      volume: part.volume,
      timestamp: part.timestamp,
      counts: part.takeCounts(),
      positions: part.takePositions(),
    };
    part.free();
    steps.push(step);
    transfer.push(step.counts.buffer, step.positions.buffer);
  }
  data.free();
  return [steps, transfer];
}

type PaintRequest = Extract<WorkerRequest, { kind: "platerPaintedFacets" | "platerPaintStep" }>;

export function handlePaintRequest(
  request: PaintRequest,
  sessions: Map<number, PlaterSession>,
): [unknown, Transferable[]] {
  const session = sessionFor(request.sessionId, sessions);
  if (request.kind === "platerPaintedFacets") {
    return paintedFacets(session, request.object, request.volume, request.channel);
  }
  return paintStep(session, request.object, request.volume, request.channel, JSON.stringify(request.press));
}
