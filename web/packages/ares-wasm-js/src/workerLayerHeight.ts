import type { PlaterSession, PresetCatalog } from "./wasm/ares_wasm.js";
import type { WorkerRequest } from "./protocol.js";
import { sessionFor } from "./platerEdit.js";
import { catalogHandleFor } from "./workerCatalog.js";
import { dropPlateViewers } from "./workerViewer.js";

type LayerHeightRequest = Extract<WorkerRequest, { kind: "platerLayerHeightProfile" | "platerLayerHeightTexture" }>;

export function handleLayerHeight(
  request: LayerHeightRequest,
  sessions: Map<number, PlaterSession>,
  catalogs: Map<number, PresetCatalog>,
): [unknown, Transferable[]] {
  if (request.kind === "platerLayerHeightTexture") {
    const texture = sessionFor(request.sessionId, sessions).layerHeightBrushTexture(request.object);
    return [texture, [texture.buffer]];
  }
  const { sessionId, object, edit, settings } = request;
  const active = sessionFor(sessionId, sessions);
  const json = JSON.stringify(edit);
  const result = (
    "overrides" in settings
      ? active.editLayerHeightProfile(object, json, settings.overrides)
      : active.editLayerHeightProfileWithProfiles(
          object,
          json,
          catalogHandleFor(settings.catalog, catalogs),
          JSON.stringify([settings.selection, settings.options]),
        )
  ) as { profile: Float64Array<ArrayBuffer>; hasVariableLayer: boolean };
  if (edit.op === "adaptive" || edit.op === "smooth" || edit.op === "reset" || edit.op === "brushAccept")
    dropPlateViewers(sessionId);
  return [result, [result.profile.buffer]];
}
