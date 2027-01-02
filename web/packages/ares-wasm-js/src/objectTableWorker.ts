import type { ObjectTableWorkerRequest } from "./objectTableProtocol.js";
import { sessionFor } from "./platerEdit.js";
import type { PlaterSession } from "./wasm/ares_wasm.js";
import { dropPlateViewers } from "./workerViewer.js";
import { sceneResult } from "./workerScene.js";

export function handleObjectTable(
  request: ObjectTableWorkerRequest,
  sessions: Map<number, PlaterSession>,
): [unknown, Transferable[]] {
  const active = sessionFor(request.sessionId, sessions);
  switch (request.kind) {
    case "platerObjectTable":
      return [JSON.parse(active.objectTable(request.sort ? JSON.stringify(request.sort) : undefined)), []];
    case "platerObjectTableSidePanel":
      return [JSON.parse(active.objectTableSidePanel(JSON.stringify(request.row), request.category)), []];
    case "platerObjectTableEdit": {
      const outcome = JSON.parse(active.objectTableRequest(request.request));
      dropPlateViewers(request.sessionId);
      const [scene, transfers] = sceneResult(active.scene());
      return [{ outcome, layout: JSON.parse(active.layout()), scene }, transfers];
    }
    case "platerObjectTablePastePlan":
      return [JSON.parse(active.objectTablePastePlan(request.request)), []];
  }
}
