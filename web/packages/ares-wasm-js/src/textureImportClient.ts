import type {
  TextureImportComputeResult,
  TextureImportInfo,
  TextureImportPainted,
  TextureImportRepairDecision,
  TextureImportResource,
  TexturedMatchState,
  TexturedImportApplied,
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
    match(handleId: number, existing: readonly string[], autoMerge: boolean): Promise<TexturedMatchState> {
      return call({
        kind: "textureImportMatch",
        handleId,
        existing: JSON.stringify(existing),
        autoMerge,
      }) as Promise<TexturedMatchState>;
    },
    close(handleId: number): Promise<void> {
      return call({ kind: "textureImportClose", handleId }) as Promise<void>;
    },
  };
}

export function applyTexturedImportRequest(
  sessionId: number,
  object: number,
  painted: TextureImportPainted,
  state: TexturedMatchState,
) {
  return {
    kind: "platerApplyTexturedImport" as const,
    sessionId,
    object,
    painted: JSON.stringify(painted),
    state: JSON.stringify(state),
  };
}

export type AppliedTexturedImport = { applied: TexturedImportApplied; layout: PlaterLayout };
