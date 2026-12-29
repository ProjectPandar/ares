import type { CutPlaneRequest, CutPlaneResponse } from "./cutPlaneProtocol.js";
import { sessionFor } from "./platerEdit.js";
import type { PlaterSession } from "./wasm/ares_wasm.js";

/** Applies one cut-plane frame request to its session. */
export function handleCutPlane(
  request: CutPlaneRequest,
  sessions: Map<number, PlaterSession>,
): [CutPlaneResponse, Transferable[]] {
  const active = sessionFor(request.sessionId, sessions);
  if (request.globalOverrides) active.setGlobalProcessOverrides(JSON.stringify(request.globalOverrides));
  const operation = request.operation;
  switch (operation.op) {
    case "open":
      return [{ state: JSON.parse(active.cutPlaneOpen(operation.object, operation.instance)) }, []];
    case "state": {
      const raw = active.cutPlaneState();
      return [{ state: raw === undefined ? null : JSON.parse(raw) }, []];
    }
    case "setCenter":
      return [{ state: JSON.parse(active.cutPlaneSetCenter(...operation.center)) }, []];
    case "setRotation":
      return [{ state: JSON.parse(active.cutPlaneSetRotation(...operation.degrees)) }, []];
    case "reset":
      return [{ state: JSON.parse(active.cutPlaneReset()) }, []];
    case "close":
      active.cutPlaneClose();
      return [{ state: null }, []];
  }
}
