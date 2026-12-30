import { ModelFileBatch, type ModelFileHandle } from "./wasm/ares_wasm.js";
import type { ModelFileRequest } from "./primitiveProtocol.js";
import type { PlaterSession, PresetCatalog } from "./wasm/ares_wasm.js";
import { readModelFile } from "./wasm/ares_wasm.js";
import type { WorkerRequest } from "./protocol.js";
import { catalogHandleFor } from "./workerCatalog.js";
import { sceneResult } from "./workerScene.js";

/** Add Models / Load part requests over the worker's open model-file handles. */
export function handleModelFile(
  request: ModelFileRequest,
  sessions: Map<number, PlaterSession>,
  modelFiles: Map<number, ModelFileHandle>,
): [unknown, Transferable[]] {
  const active = sessions.get(request.sessionId);
  if (!active) throw new Error("Plater session is closed");
  if (request.kind === "platerAddModelFile") {
    const batch = new ModelFileBatch();
    for (const entry of request.handles) {
      const handle = modelFiles.get(entry.handleId);
      if (!handle) throw new Error("Model file handle is closed");
      modelFiles.delete(entry.handleId);
      try {
        batch.push(handle, JSON.stringify(entry.decisions));
      } finally {
        handle.free();
      }
    }
    try {
      return [JSON.parse(active.addModelFiles(batch, request.mergeFiles, request.autoDrop)), []];
    } finally {
      batch.free();
    }
  }
  return [
    JSON.parse(
      active.loadPartFile(
        request.object,
        request.instance,
        JSON.stringify({ filename: request.filename, volumeType: request.volumeType }),
        request.input,
      ),
    ),
    [],
  ];
}

type NamedModelFileRequest = Extract<
  WorkerRequest,
  { kind: "modelFileRead" | "modelFileFinish" | "modelFileFinishWithProfiles" | "modelFileDiscard" }
>;

function takeModelFile(modelFiles: Map<number, ModelFileHandle>, handleId: number): ModelFileHandle {
  const modelHandle = modelFiles.get(handleId);
  if (!modelHandle) throw new Error(`model file handle ${handleId} is not open`);
  modelFiles.delete(handleId);
  return modelHandle;
}

export function handleNamedModelFile(
  request: NamedModelFileRequest,
  sessions: Map<number, PlaterSession>,
  modelFiles: Map<number, ModelFileHandle>,
  catalogs: Map<number, PresetCatalog>,
): [unknown, Transferable[]] {
  switch (request.kind) {
    case "modelFileRead": {
      const modelHandle = readModelFile(request.input, request.filename);
      try {
        const info = JSON.parse(modelHandle.info());
        modelFiles.set(request.handleId, modelHandle);
        return [info, []];
      } catch (error) {
        modelHandle.free();
        throw error;
      }
    }
    case "modelFileFinish": {
      const modelHandle = takeModelFile(modelFiles, request.handleId);
      try {
        return sceneResult(
          modelHandle.finish(request.decisions, request.preferredOrientation, request.bedX, request.bedY),
        );
      } finally {
        modelHandle.free();
      }
    }
    case "modelFileFinishWithProfiles": {
      const modelHandle = takeModelFile(modelFiles, request.handleId);
      try {
        const created = modelHandle.finishWithProfiles(
          request.decisions,
          catalogHandleFor(request.catalog, catalogs),
          request.selection,
          request.options,
        );
        try {
          sessions.set(request.sessionId, created);
          const result = sceneResult(created.scene());
          return [{ scene: result[0], sessionId: request.sessionId }, result[1]];
        } catch (error) {
          sessions.delete(request.sessionId);
          created.free();
          throw error;
        }
      } finally {
        modelHandle.free();
      }
    }
    case "modelFileDiscard":
      modelFiles.get(request.handleId)?.free();
      modelFiles.delete(request.handleId);
      return [undefined, []];
  }
}
