import type { PlatePictures } from "./types.js";
import type { PlaterSession } from "./wasm/ares_wasm.js";

/** Archive bytes for the worker with the buffer marked transferable. */
export function bytesResult(project: Uint8Array): [unknown, Transferable[]] {
  return [project, [project.buffer as ArrayBuffer]];
}

/** Window STL export result for the worker: `{bytes, names, notices}` with its buffer transferable. */
export function exportStlResult(
  session: PlaterSession,
  targetsJson: string | null,
  selectionJson: string | null,
  multiStls: boolean,
): [unknown, Transferable[]] {
  const result = session.exportStl(targetsJson ?? undefined, selectionJson ?? undefined, multiStls) as {
    bytes: Uint8Array<ArrayBuffer>;
    names: string[];
    notices: string[];
  };
  return [result, [result.bytes.buffer]];
}
/** Metadata JSON and pixel bytes for a wasm export method's optional pictures payload. */
export function picturePayload(pictures?: PlatePictures): [string | undefined, Uint8Array | undefined] {
  if (!pictures || pictures.plates.length === 0) return [undefined, undefined];
  return [JSON.stringify({ plates: pictures.plates }), pictures.pixels];
}

/** Window DRC export result for the worker: `{bytes, names, notices}` with its buffer transferable. */
export function exportDrcResult(
  session: PlaterSession,
  targetsJson: string | null,
  selectionJson: string | null,
  multiDrcs: boolean,
  bits: number,
): [unknown, Transferable[]] {
  const result = session.exportDrc(targetsJson ?? undefined, selectionJson ?? undefined, multiDrcs, bits) as {
    bytes: Uint8Array<ArrayBuffer>;
    names: string[];
    notices: string[];
  };
  return [result, [result.bytes.buffer]];
}
