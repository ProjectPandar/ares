import type {
  DecomposeDialogState,
  DecomposeMode,
  ExistingFilamentInput,
  TextureAutoMixMode,
  TextureImportComputeResult,
  TextureImportInfo,
  TextureImportPreview,
  TextureImportRepairDecision,
  TextureImportResource,
  TexturedImportApplied,
  TexturedMatchState,
} from "./textureImportProtocol.js";
import type { RequestBody } from "./protocol.js";
import type { PlaterLayout } from "./types.js";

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
    autoMix(handleId: number, mode: TextureAutoMixMode): Promise<TexturedMatchState> {
      return call({ kind: "textureImportAutoMix", handleId, mode }) as Promise<TexturedMatchState>;
    },
    resetAutoMix(handleId: number, autoMerge: boolean): Promise<TexturedMatchState> {
      return call({ kind: "textureImportResetAutoMix", handleId, autoMerge }) as Promise<TexturedMatchState>;
    },
    addMaterial(handleId: number, cluster: number, hex: string): Promise<TexturedMatchState> {
      return call({ kind: "textureImportAddMaterial", handleId, cluster, hex }) as Promise<TexturedMatchState>;
    },
    decomposeDialog(handleId: number, cluster: number, preferredType: string | null): Promise<DecomposeDialogState> {
      return call({
        kind: "textureImportDecomposeDialog",
        handleId,
        cluster,
        preferredType,
      }) as Promise<DecomposeDialogState>;
    },
    applyDecompose(
      handleId: number,
      cluster: number,
      mode: DecomposeMode,
      preferredType: string,
    ): Promise<TexturedMatchState> {
      return call({
        kind: "textureImportApplyDecompose",
        handleId,
        cluster,
        mode,
        preferredType,
      }) as Promise<TexturedMatchState>;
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

export type AppliedTexturedImport = { applied: TexturedImportApplied; layout: PlaterLayout };
