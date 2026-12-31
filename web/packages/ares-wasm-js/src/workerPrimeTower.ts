import type { WorkerRequest } from "./protocol.js";
import { sessionFor } from "./platerEdit.js";
import type { PlaterSession, PresetCatalog } from "./wasm/ares_wasm.js";
import { catalogHandleFor } from "./workerCatalog.js";

/** Prime tower previews with the selected presets or option overrides when the request carries them. */
export function primeTowerPreviewsResult(
  request: Extract<WorkerRequest, { kind: "platerPrimeTowerPreviews" }>,
  sessions: Map<number, PlaterSession>,
  catalogs: Map<number, PresetCatalog>,
): [unknown, Transferable[]] {
  const active = sessionFor(request.sessionId, sessions);
  if (!request.settings) return [active.primeTowerPreviews(), []];
  const result =
    "overrides" in request.settings
      ? active.primeTowerPreviewsWithOverrides(request.settings.overrides)
      : active.primeTowerPreviewsWithProfiles(
          catalogHandleFor(request.settings.catalog, catalogs),
          JSON.stringify([request.settings.selection, request.settings.options]),
        );
  return [result, []];
}
