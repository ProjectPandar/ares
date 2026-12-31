import {
  PlaterSession,
  type PresetCatalog,
  createPlaterSessionFromStep,
  createPlaterSessionEmptyWithProfiles,
} from "./wasm/ares_wasm.js";
import type { WorkerRequest } from "./protocol.js";
import { freeSnapshots, sessionFor } from "./platerEdit.js";
import { catalogHandleFor } from "./workerCatalog.js";
import { dropPlateViewers } from "./workerViewer.js";

function replaceSession(sessions: Map<number, PlaterSession>, sessionId: number, next: PlaterSession) {
  if (sessions.has(sessionId)) {
    dropPlateViewers(sessionId);
    freeSnapshots(sessionId);
    sessions.get(sessionId)?.free();
  }
  sessions.set(sessionId, next);
}

type Request = Extract<
  WorkerRequest,
  {
    kind: "platerCreate" | "platerCreateEmptyWithProfiles" | "platerCreateFromStep" | "platerProfileSettings";
  }
>;

export function handlePlaterSource(
  request: Request,
  sessions: Map<number, PlaterSession>,
  catalogs: Map<number, PresetCatalog>,
): unknown {
  switch (request.kind) {
    case "platerCreate":
      replaceSession(sessions, request.sessionId, new PlaterSession(request.input, request.filename));
      return;

    case "platerCreateEmptyWithProfiles": {
      const { sessionId, catalog, selection, options } = request;
      replaceSession(
        sessions,
        sessionId,
        createPlaterSessionEmptyWithProfiles(catalogHandleFor(catalog, catalogs), selection, options),
      );
      return;
    }

    case "platerCreateFromStep":
      replaceSession(sessions, request.sessionId, createPlaterSessionFromStep(request.input, request.stepImport));
      return;

    case "platerProfileSettings": {
      const { sessionId, catalog, selection, options } = request;
      return JSON.parse(
        sessionFor(sessionId, sessions).profileSettings(catalogHandleFor(catalog, catalogs), selection, options),
      );
    }
  }
}
