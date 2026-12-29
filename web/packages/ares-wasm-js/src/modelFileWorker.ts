import { ModelFileBatch, type ModelFileHandle } from "./wasm/ares_wasm.js";
import type { ModelFileRequest } from "./primitiveProtocol.js";
import type { PlaterSession } from "./wasm/ares_wasm.js";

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
