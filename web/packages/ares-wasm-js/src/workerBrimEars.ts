import type { BrimEarsResponse } from "./brimEarsProtocol.js";
import { sessionFor } from "./platerEdit.js";
import type { WorkerRequest } from "./protocol.js";
import type { PlaterSession } from "./wasm/ares_wasm.js";
import { dropPlateViewers } from "./workerViewer.js";

function parseView(raw: string | undefined) {
  return raw === undefined ? null : JSON.parse(raw);
}

/** Applies one brim-ears request to its session and returns the updated view. */
export function handleBrimEars(
  request: Extract<WorkerRequest, { kind: "platerBrimEars" }>,
  sessions: Map<number, PlaterSession>,
): [unknown, Transferable[]] {
  const active = sessionFor(request.sessionId, sessions);
  if (request.globalOverrides) active.setGlobalProcessOverrides(JSON.stringify(request.globalOverrides));
  const operation = request.operation;
  const changed = () => dropPlateViewers(request.sessionId);
  switch (operation.op) {
    case "open":
      return [{ view: JSON.parse(active.brimEarsOpen(operation.object, operation.instance)) }, []];
    case "view":
      return [{ view: parseView(active.brimEarsView()) }, []];
    case "close":
      active.brimEarsClose();
      changed();
      return [{ view: null }, []];
    case "add":
      return [{ view: JSON.parse(active.brimEarsAdd(...operation.position)) }, []];
    case "select":
      return [{ view: JSON.parse(active.brimEarsSelect(operation.index)) }, []];
    case "unselect":
      return [{ view: JSON.parse(active.brimEarsUnselect(operation.index)) }, []];
    case "clearSelection":
      return [{ view: JSON.parse(active.brimEarsClearSelection()) }, []];
    case "selectAll":
      return [{ view: JSON.parse(active.brimEarsSelectAll()) }, []];
    case "dragStart":
      return [{ view: JSON.parse(active.brimEarsDragStart(operation.index ?? undefined)) }, []];
    case "dragTo":
      return [{ view: JSON.parse(active.brimEarsDragTo(...operation.position)) }, []];
    case "dragMoved":
      return [{ view: null, dragMoved: active.brimEarsDragMoved() }, []];
    case "dragPrepareSnapshot":
      return [{ view: JSON.parse(active.brimEarsDragPrepareSnapshot()) }, []];
    case "dragEnd":
      return [{ view: JSON.parse(active.brimEarsDragEnd()) }, []];
    case "deleteSelected": {
      const view = JSON.parse(active.brimEarsDeleteSelected());
      changed();
      return [{ view }, []];
    }
    case "deleteAll": {
      const view = JSON.parse(active.brimEarsDeleteAll());
      changed();
      return [{ view }, []];
    }
    case "setNewRadius":
      return [{ view: JSON.parse(active.brimEarsSetNewRadius(operation.value)) }, []];
    case "setSelectedRadius": {
      const view = JSON.parse(active.brimEarsSetSelectedRadius(operation.value));
      changed();
      return [{ view }, []];
    }
    case "wheelRadius": {
      const view = JSON.parse(active.brimEarsWheelRadius(operation.up));
      changed();
      return [{ view }, []];
    }
    case "setMaxAngle":
      return [{ view: JSON.parse(active.brimEarsSetMaxAngle(operation.value)) }, []];
    case "setDetectionRadius":
      return [{ view: JSON.parse(active.brimEarsSetDetectionRadius(operation.value)) }, []];
    case "autoGenerateArea": {
      const view = JSON.parse(active.brimEarsAutoGenerateArea(operation.area));
      changed();
      return [{ view }, []];
    }
    case "autoGenerateFinish":
      return [{ view: JSON.parse(active.brimEarsAutoGenerateFinish()) }, []];
    case "setBrimTypePainted": {
      const view = JSON.parse(active.brimEarsSetBrimTypePainted());
      changed();
      return [{ view, layout: JSON.parse(active.layout()) } satisfies BrimEarsResponse, []];
    }
  }
}
