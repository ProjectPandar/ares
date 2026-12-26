import { sessionFor } from "./platerEdit.js";
import type { PlaterProjectOptionRequest, PurgeModeState } from "./purgeMode.js";
import { type PlaterSession, printerPurgeMode } from "./wasm/ares_wasm.js";
import { dropPlateViewers } from "./workerViewer.js";

export function handlePurgeMode(
  request: Extract<PlaterProjectOptionRequest, { kind: "platerPurgeMode" | "printerPurgeMode" }>,
  sessions: Map<number, PlaterSession>,
) {
  if (request.kind === "printerPurgeMode") return JSON.parse(printerPurgeMode(request.printer)) as PurgeModeState;
  const { sessionId, operation } = request;
  const session = sessionFor(sessionId, sessions);
  switch (operation.op) {
    case "read":
      return session.purgeMode();
    case "set": {
      const changed = session.setPurgeMode(operation.mode);
      if (changed) dropPlateViewers(sessionId);
      return changed;
    }
    case "sync": {
      const previous = session.purgeMode();
      const state = JSON.parse(session.syncPurgeMode(operation.printer)) as PurgeModeState;
      if (state.mode !== previous) dropPlateViewers(sessionId);
      return state;
    }
    case "inherit": {
      if (operation.previous === sessionId) return undefined;
      const previous = sessions.get(operation.previous);
      if (previous) session.inheritPurgeMode(previous);
      return undefined;
    }
  }
}
