import { ModelFileBatch, type ModelFileHandle, readModelFile } from "./wasm/ares_wasm.js";
import type { ModelFileRequest } from "./primitiveProtocol.js";
import type { PlaterSession } from "./wasm/ares_wasm.js";

const handles = new Map<number, ModelFileHandle>();
let nextHandle = 0;

/** Model-file read/drop and plater add-model/load-part requests. */
export function handleModelFile(
  request: ModelFileRequest,
  sessions: Map<number, PlaterSession>,
): [unknown, Transferable[]] {
  if (request.kind === "readModelFile") {
    const handle = readModelFile(request.input, request.filename);
    const handleId = nextHandle++;
    handles.set(handleId, handle);
    return [{ handleId, info: JSON.parse(handle.info()) }, []];
  }
  if (request.kind === "dropModelFile") {
    handles.get(request.handleId)?.free();
    handles.delete(request.handleId);
    return [undefined, []];
  }
  const active = sessions.get(request.sessionId);
  if (!active) throw new Error("Plater session is closed");
  if (request.kind === "platerAddModelFile") {
    const batch = new ModelFileBatch();
    for (const entry of request.handles) {
      const handle = handles.get(entry.handleId);
      if (!handle) throw new Error("Model file handle is closed");
      handles.delete(entry.handleId);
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
