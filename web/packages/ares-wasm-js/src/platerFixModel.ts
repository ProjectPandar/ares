import type { PlaterSession } from "./wasm/ares_wasm.js";
import type { FixModelResult, PlaterFixModelEdit } from "./fixModelProtocol.js";
import type { WorkerRequest } from "./protocol.js";
import { dropPlateViewers } from "./workerViewer.js";
import { sceneResult } from "./workerScene.js";

/** Applies one Fix Model request and returns its report plus the plater layout. */
export function handlePlaterFixModel(
  request: Extract<WorkerRequest, { kind: "platerFixModel" }>,
  session: PlaterSession,
): [FixModelResult, Transferable[]] {
  const edit: PlaterFixModelEdit = request.edit;
  const outcome =
    edit.mode === "objects"
      ? session.fixModel(Uint32Array.from(edit.objects), edit.keepPainting)
      : edit.mode === "volumes"
        ? session.fixModelVolumes(edit.object, Uint32Array.from(edit.volumes), edit.keepPainting)
        : session.fixAll(edit.allPlates, edit.keepPainting);
  const parsed = JSON.parse(outcome) as FixModelResult["outcome"];
  if (parsed.modifiedObjects.length > 0) dropPlateViewers(request.sessionId);
  const [scene, transfers] = sceneResult(session.scene());
  return [
    {
      outcome: parsed,
      layout: JSON.parse(session.layout()) as FixModelResult["layout"],
      scene,
    },
    transfers,
  ];
}
