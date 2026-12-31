import type { NozzleCountRequest } from "./nozzleCount.js";
import { sessionFor } from "./platerEdit.js";
import { chooseNozzleCount, type PlaterSession, printerNozzleCount } from "./wasm/ares_wasm.js";
import { dropPlateViewers } from "./workerViewer.js";

export function handleNozzleCount(request: NozzleCountRequest, sessions: Map<number, PlaterSession>) {
  if (request.kind === "printerNozzleCount")
    return JSON.parse(printerNozzleCount(request.printer, request.volumeTypes));
  if (request.kind === "chooseNozzleCount")
    return JSON.parse(chooseNozzleCount(request.dialog, request.volumeType, request.count));
  const { sessionId, operation } = request;
  const session = sessionFor(sessionId, sessions);
  switch (operation.op) {
    case "seed":
      dropPlateViewers(sessionId);
      return JSON.parse(session.seedNozzleStats(operation.printer, operation.volumeTypes));
    case "inherit": {
      if (operation.previous === sessionId) return undefined;
      const previous = sessions.get(operation.previous);
      if (previous) session.inheritNozzleStats(previous);
      return undefined;
    }
    case "state":
      return JSON.parse(session.nozzleCountState(operation.volumeTypes));
    case "dialog":
      return JSON.parse(session.nozzleCountDialog(operation.extruder, operation.volumeTypes));
    case "set":
      dropPlateViewers(sessionId);
      return JSON.parse(session.setNozzleCounts(operation.dialog, operation.volumeTypes));
    case "switch":
      dropPlateViewers(sessionId);
      return JSON.parse(session.switchNozzleVolume(operation.extruder, operation.volumeTypes, operation.recalculate));
  }
}
