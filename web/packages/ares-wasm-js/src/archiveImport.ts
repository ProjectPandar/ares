import { importThreeMf } from "./wasm/ares_wasm.js";
import type { PlaterSession } from "./wasm/ares_wasm.js";
import type { WorkerRequest } from "./protocol.js";
import type { ThreeMfImportInfo } from "./types.js";

export async function importArchive(
  request: Extract<WorkerRequest, { kind: "importThreeMf" }>,
  sessions: Map<number, PlaterSession>,
): Promise<ThreeMfImportInfo> {
  const session = await importThreeMf(
    request.input,
    request.filename,
    request.catalog,
    request.selection,
    JSON.stringify({ strategy: request.strategy, options: request.options, current_catalog: request.currentCatalog }),
  );
  const info = JSON.parse(session.importInfoJson()) as ThreeMfImportInfo;
  sessions.set(request.sessionId, session);
  return info;
}

export function currentProfiles(
  request: Extract<WorkerRequest, { kind: "platerCurrentProfiles" }>,
  sessions: Map<number, PlaterSession>,
): unknown {
  return JSON.parse(sessions.get(request.sessionId)!.currentProfilesJson(request.overrides));
}
