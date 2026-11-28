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
    JSON.stringify({ strategy: request.strategy, options: request.options }),
  );
  const info = JSON.parse(session.importInfoJson()) as ThreeMfImportInfo;
  sessions.set(request.sessionId, session);
  return info;
}

export async function importedSettings(
  request: Extract<WorkerRequest, { kind: "platerProfileSettings" | "platerCurrentProfiles" }>,
  sessions: Map<number, PlaterSession>,
): Promise<unknown> {
  const session = sessions.get(request.sessionId)!;
  return JSON.parse(
    request.kind === "platerProfileSettings"
      ? await session.importedProfileSettings(request.catalog, request.selection, request.options)
      : session.currentProfilesJson(request.overrides),
  );
}
