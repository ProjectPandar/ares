import { applyEdit } from "./platerEdit.js";
import type { WorkerRequest } from "./protocol.js";
import { PlaterClipboard, type PlaterSession, type PresetCatalog } from "./wasm/ares_wasm.js";
import { dropPlateViewer, dropPlateViewers } from "./workerViewer.js";

let clipboard: PlaterClipboard | undefined;

/** Edits that leave the model as it is. */
const COPIES = new Set<string>(["copySelection", "copyParts", "copySettings", "copyLayerRanges"]);

/** Applies the edit, drops the slice viewers it makes stale and returns the layout JSON. */
export function editPlater(
  { sessionId, edit }: Extract<WorkerRequest, { kind: "platerEdit" }>,
  session: PlaterSession,
  catalogs: Map<number, PresetCatalog>,
): string {
  // A refused part deletion can follow others of the same edit.
  if (edit.op === "cutParts" || edit.op === "deleteVolumes" || edit.op === "removeParts") dropPlateViewers(sessionId);
  applyEdit(session, edit, (clipboard ??= new PlaterClipboard()), catalogs);
  // A tick change invalidates its own plate's slice alone (Plater.cpp:8205-8210).
  if (edit.op === "setPlateTicks") dropPlateViewer(sessionId, edit.plate + 1, true);
  else if (!COPIES.has(edit.op)) dropPlateViewers(sessionId);
  return session.layout();
}
