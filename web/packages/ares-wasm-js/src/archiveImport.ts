import { importThreeMfWithCatalog } from "./wasm/ares_wasm.js";
import type { PlaterSession, PresetCatalog } from "./wasm/ares_wasm.js";
import { freeSnapshots, sessionFor } from "./platerEdit.js";
import type { WorkerRequest } from "./protocol.js";
import type { ThreeMfImportInfo } from "./types.js";
import { catalogHandleFor } from "./workerCatalog.js";
import { dropPlateViewers } from "./workerViewer.js";

export function importArchive(
  request: Extract<WorkerRequest, { kind: "importThreeMf" }>,
  sessions: Map<number, PlaterSession>,
  catalogs: Map<number, PresetCatalog>,
): ThreeMfImportInfo {
  const session = importThreeMfWithCatalog(
    request.input,
    request.filename,
    catalogHandleFor(request.catalog, catalogs),
    request.selection,
    JSON.stringify({
      strategy: request.strategy,
      options: request.options,
      current_catalog: request.currentCatalog,
      installed_filaments: request.installed_filaments ?? [],
    }),
  );
  let info: ThreeMfImportInfo;
  try {
    info = JSON.parse(session.importInfoJson()) as ThreeMfImportInfo;
  } catch (error) {
    session.free();
    throw error;
  }
  if (sessions.has(request.sessionId)) {
    dropPlateViewers(request.sessionId);
    freeSnapshots(request.sessionId);
    sessions.get(request.sessionId)?.free();
  }
  sessions.set(request.sessionId, session);
  return info;
}

export function currentProfiles(
  request: Extract<WorkerRequest, { kind: "platerCurrentProfiles" }>,
  sessions: Map<number, PlaterSession>,
): unknown {
  return JSON.parse(sessionFor(request.sessionId, sessions).currentProfilesJson(request.overrides));
}
