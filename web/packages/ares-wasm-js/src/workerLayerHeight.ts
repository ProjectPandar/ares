import type { PlaterSession, PresetCatalog } from "./wasm/ares_wasm.js";
import type { WorkerRequest } from "./protocol.js";
import { catalogHandleFor } from "./workerCatalog.js";

type Request = Extract<WorkerRequest, { kind: "platerLayerHeightProfile" }>;

/** Applies a layer-height profile edit and invalidates the plate when it changes geometry. */
export function handleLayerHeightProfile(
  request: Request,
  active: PlaterSession,
  catalogs: Map<number, PresetCatalog>,
  dropPlateViewers: (sessionId: number) => void,
): [unknown, Transferable[]] {
  const { sessionId, object, edit, settings } = request;
  const json = JSON.stringify(edit);
  const profile =
    "overrides" in settings
      ? active.editLayerHeightProfile(object, json, settings.overrides)
      : active.editLayerHeightProfileWithProfiles(
          object,
          json,
          catalogHandleFor(settings.catalog, catalogs),
          JSON.stringify([settings.selection, settings.options]),
        );
  if (edit.op === "adaptive" || edit.op === "smooth" || edit.op === "reset" || edit.op === "brushAccept")
    dropPlateViewers(sessionId);
  return [profile, [profile.buffer]];
}
