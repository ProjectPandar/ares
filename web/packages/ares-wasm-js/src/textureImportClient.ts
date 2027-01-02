import type {
  ExistingFilamentInput,
  TextureImportComputeResult,
  TextureImportInfo,
  TextureImportPreview,
  TextureImportRepairDecision,
  TextureImportResource,
  TexturedImportApplied,
  TexturedMatchState,
} from "./textureImportProtocol.js";
import type { RequestBody } from "./protocol.js";
import type { PlaterLayout, Scene } from "./types.js";

export type TextureImportCall = (body: RequestBody) => Promise<unknown>;

export function createTextureImportClient(nextHandle: () => number, call: TextureImportCall) {
  return {
    async load(
      input: Uint8Array,
      filename: string,
      resources: readonly TextureImportResource[],
    ): Promise<{ handleId: number; info: TextureImportInfo }> {
      const handleId = nextHandle();
      const info = (await call({
        kind: "textureImportLoad",
        handleId,
        input: input.slice(),
        filename,
        resources: resources.map(([name, bytes]) => [name, bytes.slice()] as const),
      })) as TextureImportInfo;
      return { handleId, info };
    },
    compute(
      handleId: number,
      request: { targetColors: number; smoothLevel: number; repairDecision: TextureImportRepairDecision },
      cancel?: Int32Array,
    ): Promise<TextureImportComputeResult> {
      return call({
        kind: "textureImportCompute",
        handleId,
        targetColors: request.targetColors,
        smoothLevel: request.smoothLevel,
        repairDecision: request.repairDecision,
        cancel,
      }) as Promise<TextureImportComputeResult>;
    },
    match(
      handleId: number,
      existing: readonly ExistingFilamentInput[],
      autoMerge: boolean,
    ): Promise<TexturedMatchState> {
      return call({
        kind: "textureImportMatch",
        handleId,
        existing: JSON.stringify(existing),
        autoMerge,
      }) as Promise<TexturedMatchState>;
    },
    retarget(handleId: number, cluster: number, filament: number): Promise<TexturedMatchState> {
      return call({ kind: "textureImportRetarget", handleId, cluster, filament }) as Promise<TexturedMatchState>;
    },
    preview(handleId: number, previewKind: "original" | "painted"): Promise<TextureImportPreview> {
      return call({ kind: "textureImportPreview", handleId, previewKind }) as Promise<TextureImportPreview>;
    },
    close(handleId: number): Promise<void> {
      return call({ kind: "textureImportClose", handleId }) as Promise<void>;
    },
  };
}

export function applyTexturedImportRequest(sessionId: number, object: number, textureHandle: number) {
  return {
    kind: "platerApplyTexturedImport" as const,
    sessionId,
    object,
    textureHandle,
  };
}

export type AppliedTexturedImport = { applied: TexturedImportApplied; layout: PlaterLayout; scene: Scene };
