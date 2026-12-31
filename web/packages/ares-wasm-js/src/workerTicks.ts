import type { WorkerRequest } from "./protocol.js";
import { sessionFor } from "./platerEdit.js";
import type { PlaterSession } from "./wasm/ares_wasm.js";
import { catalogHandleFor } from "./workerCatalog.js";
import type { PresetCatalog } from "./wasm/ares_wasm.js";

/** The plate's slider ticks, with the selected presets or option overrides when the request carries them. */
export function plateTicksResult(
  request: Extract<WorkerRequest, { kind: "platerPlateTicks" }>,
  sessions: Map<number, PlaterSession>,
  catalogs: Map<number, PresetCatalog>,
): [unknown, Transferable[]] {
  const active = sessionFor(request.sessionId, sessions);
  if (!request.settings) return [JSON.parse(active.plateTicks(request.plate)), []];
  const result =
    "overrides" in request.settings
      ? active.plateTicksWithOverrides(request.plate, request.settings.overrides)
      : active.plateTicksWithProfiles(
          request.plate,
          catalogHandleFor(request.settings.catalog, catalogs),
          JSON.stringify([request.settings.selection, request.settings.options]),
        );
  return [JSON.parse(result), []];
}
