import type { WorkerRequest } from "./protocol.js";
import { sessionFor } from "./platerEdit.js";
import type { PlaterSession, PresetCatalog } from "./wasm/ares_wasm.js";
import { catalogHandleFor } from "./workerCatalog.js";

/** The IDEX/IQEX plate modes, composed from the selected presets or option overrides. */
export function imexModesResult(
  request: Extract<WorkerRequest, { kind: "platerPlateImexModes" }>,
  sessions: Map<number, PlaterSession>,
  catalogs: Map<number, PresetCatalog>,
): [unknown, Transferable[]] {
  const active = sessionFor(request.sessionId, sessions);
  if (!request.settings) return [JSON.parse(active.plateImexModes()), []];
  const result =
    "overrides" in request.settings
      ? active.plateImexModesWithOverrides(request.settings.overrides)
      : active.plateImexModesWithProfiles(
          catalogHandleFor(request.settings.catalog, catalogs),
          JSON.stringify([request.settings.selection, request.settings.options]),
        );
  return [JSON.parse(result), []];
}
