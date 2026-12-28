import { sessionFor } from "./platerEdit.js";
import type { PlaterSession } from "./wasm/ares_wasm.js";
import type { WorkerRequest } from "./protocol.js";

type SpiralVaseRequest = Extract<WorkerRequest, { kind: "platerPlateSpiralMode" | "platerSetPlateSpiralMode" }>;

/** The plate spiral-vase requests of the worker (`PartPlate.cpp:423-440,575-596`). */
export function handleSpiralVase(
  request: SpiralVaseRequest,
  sessions: Map<number, PlaterSession>,
  dropPlateViewer: (sessionId: number, plate: number, keepOnScreen?: boolean) => void,
): [unknown, Transferable[]] {
  switch (request.kind) {
    case "platerPlateSpiralMode": {
      const session = sessionFor(request.sessionId, sessions);
      if (request.globalOverrides) session.setGlobalProcessOverrides(JSON.stringify(request.globalOverrides));
      return [JSON.parse(session.plateSpiralMode(request.index)), []];
    }
    case "platerSetPlateSpiralMode": {
      const { sessionId, index, value, globalOverrides } = request;
      const session = sessionFor(sessionId, sessions);
      if (globalOverrides) session.setGlobalProcessOverrides(JSON.stringify(globalOverrides));
      const layout = session.setPlateSpiralMode(index, value);
      if (layout !== undefined) dropPlateViewer(sessionId, index + 1);
      return [layout === undefined ? null : JSON.parse(layout), []];
    }
  }
}
