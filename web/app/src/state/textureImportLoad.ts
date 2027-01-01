import type { TextureImportInfo, TextureImportResource } from "@ares-slicer/wasm";
import { slicer } from "./slicer";
import { askTextureImportDialog, type TextureImportSlot } from "./textureImport";

export interface PendingTexture {
  textureHandle: number;
  inputIndex: number;
  handleId: number;
  filename: string;
  info: TextureImportInfo;
}

export interface TextureCandidate {
  inputIndex: number;
  handleId: number;
  filename: string;
  bytes: Uint8Array;
  resources: readonly TextureImportResource[];
}

export async function loadTextureCandidates(
  candidates: readonly TextureCandidate[],
  openHandles: Set<number>,
): Promise<PendingTexture[]> {
  const pending: PendingTexture[] = [];
  for (const candidate of candidates) {
    if (!/\.(obj|glb)$/i.test(candidate.filename)) continue;
    const loaded = await slicer.textureImport.load(candidate.bytes, candidate.filename, candidate.resources);
    if (loaded.info.hasImportableTexture) {
      openHandles.add(loaded.handleId);
      pending.push({
        textureHandle: loaded.handleId,
        inputIndex: candidate.inputIndex,
        handleId: candidate.handleId,
        filename: candidate.filename,
        info: loaded.info,
      });
    } else {
      await slicer.textureImport.close(loaded.handleId);
    }
  }
  return pending;
}

export async function askTextureImports(
  pendingTextures: readonly PendingTexture[],
  openHandles: Set<number>,
  slots: readonly TextureImportSlot[],
  isCurrent: () => boolean,
): Promise<{
  removed: Set<number>;
  pendingPaints: Map<number, number>;
  suppressed: Set<number>;
  cancelled: boolean;
}> {
  const removed = new Set<number>();
  const pendingPaints = new Map<number, number>();
  const suppressed = new Set<number>();
  for (const pending of pendingTextures) {
    if (!isCurrent()) return { removed, pendingPaints, suppressed, cancelled: true };
    const answer = await askTextureImportDialog({
      filename: pending.filename,
      handleId: pending.textureHandle,
      info: pending.info,
      slots,
    });
    if (!answer || answer.kind === "cancelled") {
      openHandles.delete(pending.textureHandle);
      await slicer.textureImport.close(pending.textureHandle);
      removed.add(pending.handleId);
      continue;
    }
    suppressed.add(pending.inputIndex);
    if (answer.kind === "confirmed") {
      pendingPaints.set(pending.handleId, pending.textureHandle);
    } else {
      openHandles.delete(pending.textureHandle);
      await slicer.textureImport.close(pending.textureHandle);
    }
  }
  return { removed, pendingPaints, suppressed, cancelled: false };
}
