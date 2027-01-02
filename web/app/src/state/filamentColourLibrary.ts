import { loadBambuFilamentIds, loadFilamentColourCodes } from "@ares-slicer/profiles";
import type { FilamentColourLibrary } from "@ares-slicer/wasm";
import { slicer } from "./slicer";

let cached: Promise<FilamentColourLibrary> | undefined;

async function load(): Promise<FilamentColourLibrary> {
  const decoder = new TextDecoder();
  const [codes, ids] = await Promise.all([loadFilamentColourCodes(), loadBambuFilamentIds()]);
  return slicer.filamentColourLibrary(decoder.decode(codes), decoder.decode(ids));
}

/** Loads both official filament assets at the first opening and keeps the parsed table. */
export function filamentColourLibrary(): Promise<FilamentColourLibrary> {
  if (!cached) {
    const pending = load();
    cached = pending;
    void pending.catch(() => {
      if (cached === pending) cached = undefined;
    });
  }
  return cached;
}
