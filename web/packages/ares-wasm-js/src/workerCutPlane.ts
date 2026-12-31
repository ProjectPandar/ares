import type { CutPlaneRequest, CutPlaneResponse } from "./cutPlaneProtocol.js";
import { sessionFor } from "./platerEdit.js";
import type { PlaterSession } from "./wasm/ares_wasm.js";

function response(active: PlaterSession, accepted?: boolean, closed = false): [CutPlaneResponse, Transferable[]] {
  if (closed)
    return [{ state: null, connectors: [], validation: null, ...(accepted === undefined ? {} : { accepted }) }, []];
  const raw = active.cutPlaneState();
  if (raw === undefined) {
    return [{ state: null, connectors: [], validation: null, ...(accepted === undefined ? {} : { accepted }) }, []];
  }
  return [
    {
      state: JSON.parse(raw),
      connectors: JSON.parse(active.cutPlaneConnectors()),
      validation: JSON.parse(active.cutPlaneValidation()),
      ...(accepted === undefined ? {} : { accepted }),
    },
    [],
  ];
}

/** Applies one cut-plane frame or connector request to its session. */
export function handleCutPlane(
  request: CutPlaneRequest,
  sessions: Map<number, PlaterSession>,
): [CutPlaneResponse, Transferable[]] {
  const active = sessionFor(request.sessionId, sessions);
  if (request.globalOverrides) active.setGlobalProcessOverrides(JSON.stringify(request.globalOverrides));
  const operation = request.operation;
  switch (operation.op) {
    case "open":
      active.cutPlaneOpen(operation.object, operation.instance);
      return response(active);
    case "state":
      return response(active);
    case "setCenter":
      active.cutPlaneSetCenter(...operation.center);
      return response(active);
    case "setRotation":
      active.cutPlaneSetRotation(...operation.degrees);
      return response(active);
    case "reset":
      active.cutPlaneReset();
      return response(active);
    case "close":
      active.cutPlaneClose();
      return response(active, undefined, true);
    case "flip":
      active.cutPlaneFlip();
      return response(active);
    case "togglePart":
      active.cutPlaneTogglePart(JSON.stringify(operation.origin), JSON.stringify(operation.direction));
      return response(active);
    case "shift":
      active.cutPlaneShift(operation.delta);
      return response(active);
    case "dragMove":
      active.cutPlaneDragMove(JSON.stringify(operation.request));
      return response(active);
    case "dragRotate":
      active.cutPlaneDragRotate(JSON.stringify(operation.request));
      return response(active);
    case "cutLine":
      return response(active, active.cutPlaneCutLine(JSON.stringify(operation.request)));
    case "connectorAdd":
      active.cutConnectorAdd(JSON.stringify(operation.position));
      return response(active);
    case "connectorAddWith":
      active.cutConnectorAddWith(JSON.stringify(operation.position), JSON.stringify(operation.template));
      return response(active);
    case "connectorsReplace":
      active.cutConnectorsReplace(JSON.stringify(operation.connectors));
      return response(active);
    case "connectorMove":
      active.cutConnectorMove(operation.index, JSON.stringify(operation.position));
      return response(active);
    case "connectorRemove":
      active.cutConnectorRemove(operation.index);
      return response(active);
    case "connectorClear":
      active.cutConnectorClear();
      return response(active);
    case "grooveMetrics": {
      const [base, transfer] = response(active);
      const groove = JSON.parse(
        active.cutGrooveMetrics(JSON.stringify(operation.frame), JSON.stringify(operation.groove)),
      );
      return [{ ...base, groove }, transfer];
    }
  }
}
