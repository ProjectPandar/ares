import { loadTextureImport, type TextureImportHandle } from "./wasm/ares_wasm.js";
import type { WorkerRequest } from "./protocol.js";

type TextureImportRequest = Extract<
  WorkerRequest,
  {
    kind:
      | "textureImportLoad"
      | "textureImportCompute"
      | "textureImportMatch"
      | "textureImportRetarget"
      | "textureImportAutoMix"
      | "textureImportResetAutoMix"
      | "textureImportAddMaterial"
      | "textureImportDecomposeDialog"
      | "textureImportApplyDecompose"
      | "textureImportPreview"
      | "textureImportClose";
  }
>;

function previewBuffers(value: {
  positions?: Float32Array;
  indices?: Uint32Array;
  colors?: Uint8Array;
  uvs?: Float32Array;
  faceTextureIds?: Int32Array;
  textures?: { pixels: Uint8Array }[];
}) {
  const buffers: ArrayBuffer[] = [];
  for (const array of [value.positions, value.indices, value.colors, value.uvs, value.faceTextureIds]) {
    if (array) buffers.push(array.buffer as ArrayBuffer);
  }
  for (const texture of value.textures ?? []) buffers.push(texture.pixels.buffer as ArrayBuffer);
  return buffers;
}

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
    case "textureImportRetarget": {
      const handle = handles.get(request.handleId);
      if (!handle) throw new Error(`texture import handle ${request.handleId} is not open`);
      return [JSON.parse(handle.retarget(request.cluster, request.filament)), []];
    }
    case "textureImportAutoMix": {
      const handle = handles.get(request.handleId);
      if (!handle) throw new Error(`texture import handle ${request.handleId} is not open`);
      return [JSON.parse(handle.autoMix(request.mode)), []];
    }
    case "textureImportResetAutoMix": {
      const handle = handles.get(request.handleId);
      if (!handle) throw new Error(`texture import handle ${request.handleId} is not open`);
      return [JSON.parse(handle.resetAutoMix(request.autoMerge)), []];
    }
    case "textureImportAddMaterial": {
      const handle = handles.get(request.handleId);
      if (!handle) throw new Error(`texture import handle ${request.handleId} is not open`);
      return [JSON.parse(handle.addMaterial(request.cluster, request.hex)), []];
    }
    case "textureImportDecomposeDialog": {
      const handle = handles.get(request.handleId);
      if (!handle) throw new Error(`texture import handle ${request.handleId} is not open`);
      return [JSON.parse(handle.decomposeDialog(request.cluster, request.preferredType)), []];
    }
    case "textureImportApplyDecompose": {
      const handle = handles.get(request.handleId);
      if (!handle) throw new Error(`texture import handle ${request.handleId} is not open`);
      return [JSON.parse(handle.applyDecompose(request.cluster, request.mode, request.preferredType)), []];
    }
    case "textureImportPreview": {
      const handle = handles.get(request.handleId);
      if (!handle) throw new Error(`texture import handle ${request.handleId} is not open`);
      const preview = handle.previewMesh(request.previewKind);
      return [preview, previewBuffers(preview)];
    }
    case "textureImportClose": {
      handles.get(request.handleId)?.free();
      handles.delete(request.handleId);
      return [undefined, []];
    }
  }
}
