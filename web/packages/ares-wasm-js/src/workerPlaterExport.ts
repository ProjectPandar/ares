import type { PlaterSession, PresetCatalog } from "./wasm/ares_wasm.js";
import type { WorkerRequest } from "./protocol.js";
import { sessionFor } from "./platerEdit.js";
import { catalogHandleFor } from "./workerCatalog.js";
import { bytesResult, exportStlResult, picturePayload } from "./workerExport.js";

type ExportRequest = Extract<
  WorkerRequest,
  {
    kind:
      | "platerSaveProject"
      | "platerExportGeneric3mf"
      | "platerExportSliced"
      | "platerExportStl"
      | "platerSaveProjectWithProfiles"
      | "platerExportGeneric3mfWithProfiles";
  }
>;

export function handlePlaterExport(
  request: ExportRequest,
  sessions: Map<number, PlaterSession>,
  catalogs: Map<number, PresetCatalog>,
): [unknown, Transferable[]] {
  const session = (id: number) => sessionFor(id, sessions);
  switch (request.kind) {
    case "platerSaveProject": {
      const [meta, pixels] = picturePayload(request.pictures);
      return bytesResult(session(request.sessionId).saveProject(request.overrides, meta, pixels));
    }
    case "platerExportGeneric3mf": {
      const [meta, pixels] = picturePayload(request.pictures);
      return bytesResult(session(request.sessionId).exportGeneric3mf(request.overrides, meta, pixels));
    }
    case "platerExportSliced": {
      const [meta, pixels] = picturePayload(request.pictures);
      const ids = request.plateIds ?? [];
      const plates = ids.map((id, index) => [id, request.gcodes?.[index] ?? new Uint8Array()]);
      return bytesResult(session(request.sessionId).exportSlicedFile(request.overrides, plates, meta, pixels));
    }
    case "platerExportStl":
      return exportStlResult(session(request.sessionId), request.targetsJson, request.selectionJson, request.multiStls);
    case "platerSaveProjectWithProfiles":
    case "platerExportGeneric3mfWithProfiles": {
      const { sessionId, catalog, selection, options } = request;
      const [meta, pixels] = picturePayload(request.pictures);
      const pictures = meta !== undefined && pixels !== undefined ? [meta, pixels] : undefined;
      const target = session(sessionId);
      const presetHandle = catalogHandleFor(catalog, catalogs);
      return bytesResult(
        request.kind === "platerSaveProjectWithProfiles"
          ? target.saveProjectWithProfiles(presetHandle, selection, options, pictures)
          : target.exportGeneric3mfWithProfiles(presetHandle, selection, options, pictures),
      );
    }
  }
}
