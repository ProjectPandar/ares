import { freeSnapshots, handlePlaterSnapshots, sessionFor } from "./platerEdit.js";
import type { WorkerRequest } from "./protocol.js";
import type { PlaterSession } from "./wasm/ares_wasm.js";
import { sceneResult } from "./workerScene.js";
import { dropPlateViewers } from "./workerViewer.js";

type QueryRequest = Extract<
  WorkerRequest,
  {
    kind:
      | "platerScene"
      | "platerPublishedOpen"
      | "platerOpenedPresets"
      | "platerTakeCalibrationEdits"
      | "platerTakeCalibrationNotices"
      | "platerLayOnFacePlanes"
      | "platerListDropTargets"
      | "platerInvalidValues"
      | "platerPlateTicks"
      | "platerArrangeSettings"
      | "platerFree"
      | "platerTakeSnapshot"
      | "platerLoadSnapshot"
      | "platerDropSnapshots";
  }
>;

export function handlePlaterQueries(
  request: QueryRequest,
  sessions: Map<number, PlaterSession>,
): [unknown, Transferable[]] {
  if (
    request.kind === "platerTakeSnapshot" ||
    request.kind === "platerLoadSnapshot" ||
    request.kind === "platerDropSnapshots"
  ) {
    return handlePlaterSnapshots(request, sessions);
  }
  if (request.kind === "platerFree") {
    dropPlateViewers(request.sessionId);
    freeSnapshots(request.sessionId);
    sessions.get(request.sessionId)?.free();
    sessions.delete(request.sessionId);
    return [undefined, []];
  }
  const active = sessionFor(request.sessionId, sessions);
  switch (request.kind) {
    case "platerScene":
      return sceneResult(active.scene());
    case "platerPublishedOpen":
      return [JSON.parse(active.publishedOpenJson()), []];
    case "platerOpenedPresets":
      return [JSON.parse(active.openedPresetsJson()), []];
    case "platerTakeCalibrationEdits":
      return [JSON.parse(active.takeCalibrationEdits()), []];
    case "platerTakeCalibrationNotices":
      return [JSON.parse(active.takeCalibrationNotices()), []];
    case "platerLayOnFacePlanes":
      return [JSON.parse(active.layOnFacePlanes(request.object, request.instance)), []];
    case "platerListDropTargets":
      return [Uint32Array.from(active.listDropTargets(request.object, request.volume)), []];
    case "platerInvalidValues":
      return [JSON.parse(active.invalidValues()), []];
    case "platerPlateTicks":
      return [JSON.parse(active.plateTicks(request.plate)), []];
    case "platerArrangeSettings":
      return [
        {
          defaults: JSON.parse(active.defaultArrangeSettings()),
          key: active.arrangeSettingsKey(),
          showsCalibrationRegion: active.showsCalibrationRegion(),
        },
        [],
      ];
  }
}
