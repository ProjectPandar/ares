import { importThreeMf } from "./wasm/ares_wasm.js";
import type { PlaterSession, PresetCatalog } from "./wasm/ares_wasm.js";
import type { WorkerRequest } from "./protocol.js";
import type { ThreeMfImportInfo } from "./types.js";
import { catalogHandleFor } from "./workerCatalog.js";

export async function importArchive(
  request: Extract<WorkerRequest, { kind: "importThreeMf" }>,
  sessions: Map<number, PlaterSession>,
): Promise<ThreeMfImportInfo> {
  const session = await importThreeMf(
    request.input,
    request.filename,
    request.catalog,
    request.selection,
    JSON.stringify({ strategy: request.strategy, options: request.options }),
  );
  const info = JSON.parse(session.importInfoJson()) as ThreeMfImportInfo;
  sessions.set(request.sessionId, session);
  return info;
}

export async function importedSettings(
  request: Extract<WorkerRequest, { kind: "platerProfileSettings" | "platerCurrentProfiles" }>,
  sessions: Map<number, PlaterSession>,
  catalogs: Map<number, PresetCatalog>,
): Promise<unknown> {
  const session = sessions.get(request.sessionId)!;
  if (request.kind === "platerCurrentProfiles") return JSON.parse(session.currentProfilesJson(request.overrides));
  const { catalog, selection, options } = request;
  return JSON.parse(
    typeof catalog === "number"
      ? session.profileSettings(catalogHandleFor(catalog, catalogs), selection, options)
      : await session.importedProfileSettings(catalog, selection, options),
  );
}
