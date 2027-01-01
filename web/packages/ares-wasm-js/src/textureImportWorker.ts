import { loadTextureImport, type TextureImportHandle } from "./wasm/ares_wasm.js";
import type { WorkerRequest } from "./protocol.js";

type TextureImportRequest = Extract<
  WorkerRequest,
  { kind: "textureImportLoad" | "textureImportCompute" | "textureImportMatch" | "textureImportClose" }
>;

export function handleTextureImport(
  request: TextureImportRequest,
  handles: Map<number, TextureImportHandle>,
): [unknown, Transferable[]] {
  switch (request.kind) {
    case "textureImportLoad": {
      const handle = loadTextureImport(request.input, request.filename, request.resources as never);
      try {
        const info = JSON.parse(handle.info());
        handles.set(request.handleId, handle);
        return [info, []];
      } catch (error) {
        handle.free();
        throw error;
      }
    }
    case "textureImportCompute": {
      const handle = handles.get(request.handleId);
      if (!handle) throw new Error(`texture import handle ${request.handleId} is not open`);
      const cancel = request.cancel;
      const result = handle.compute(request.targetColors, request.smoothLevel, request.repairDecision, () =>
        cancel && cancel.length > 0 ? Atomics.load(cancel, 0) !== 0 : false,
      );
      return [JSON.parse(result), []];
    }
    case "textureImportMatch": {
      const handle = handles.get(request.handleId);
      if (!handle) throw new Error(`texture import handle ${request.handleId} is not open`);
      return [JSON.parse(handle.matchState(request.existing, request.autoMerge)), []];
    }
    case "textureImportClose": {
      handles.get(request.handleId)?.free();
      handles.delete(request.handleId);
      return [undefined, []];
    }
  }
}
