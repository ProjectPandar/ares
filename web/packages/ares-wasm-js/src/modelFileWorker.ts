import { GeometryFileBatch, ModelFileBatch, type PreparedGeometry, type ModelFileHandle } from "./wasm/ares_wasm.js";
import type { ModelFileRequest } from "./primitiveProtocol.js";
import type { PlaterSession } from "./wasm/ares_wasm.js";

/** Add Models / Load part requests over the worker's open model-file handles. */
export function handleModelFile(
  request: ModelFileRequest,
  sessions: Map<number, PlaterSession>,
  modelFiles: Map<number, ModelFileHandle>,
  prepared: Map<string, PreparedGeometry>,
): [unknown, Transferable[]] {
  const key = (sessionId: number, preparedId: number) => `${sessionId}:${preparedId}`;
  if (request.kind === "platerDiscardGeometryFiles") {
    prepared.get(key(request.sessionId, request.preparedId))?.free();
    prepared.delete(key(request.sessionId, request.preparedId));
    return [undefined, []];
  }
  const active = sessions.get(request.sessionId);
  if (!active) throw new Error("Plater session is closed");
  if (request.kind === "platerPrepareGeometryFiles") {
    const batch = new GeometryFileBatch();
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
      const geometry = active.prepareGeometryFiles(batch, request.mergeFiles, request.autoDrop);
      try {
        const response = {
          preparedId: request.preparedId,
          questions: JSON.parse(geometry.questions()) as unknown[],
        };
        prepared.set(key(request.sessionId, request.preparedId), geometry);
        return [response, []];
      } catch (error) {
        geometry.free();
        throw error;
      }
    } finally {
      batch.free();
    }
  }
  if (request.kind === "platerAddGeometryFiles") {
    const geometry = prepared.get(key(request.sessionId, request.preparedId));
    if (!geometry) throw new Error("Prepared geometry is closed");
    prepared.delete(key(request.sessionId, request.preparedId));
    try {
      return [JSON.parse(active.addGeometryFiles(geometry, JSON.stringify(request.answers))), []];
    } finally {
      geometry.free();
    }
  }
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
  if (request.kind === "platerReplaceVolumeWithModelFile") {
    const handle = modelFiles.get(request.handleId);
    if (!handle) throw new Error("Model file handle is closed");
    modelFiles.delete(request.handleId);
    try {
      const outcome = active.replaceVolumeWithModelFile(
        JSON.stringify({
          object: request.object,
          volume: request.volume,
          filename: request.filename,
          keepPainting: request.keepPainting,
        }),
        handle,
      );
      return [{ outcome, layout: JSON.parse(active.layout()) }, []];
    } finally {
      handle.free();
    }
  }
  if (request.kind === "platerReplaceAllVolumesWithModelFiles") {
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
      const statuses = active.replaceAllVolumesWithModelFiles(
        JSON.stringify({
          targets: request.targets,
          filenames: request.filenames,
          keepPainting: request.keepPainting,
        }),
        batch,
      );
      return [{ statuses: JSON.parse(statuses), layout: JSON.parse(active.layout()) }, []];
    } finally {
      batch.free();
    }
  }
  if (request.kind === "platerLoadPartFile") {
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
  throw new Error("Unhandled model file request");
}
