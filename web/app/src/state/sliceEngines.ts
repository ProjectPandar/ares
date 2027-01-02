/** How many engines a Slice all run may use; `plates` is the number of plates to slice. */
export interface SliceEngineInputs {
  cores: number;
  memoryGb?: number;
  touch: boolean;
}

/**
 * Engines for one Slice all run: never more than the plates to slice, at most
 * half the cores and four engines, one on touch devices. The measured helper
 * wasm high-water is about 0.8 GiB and the main engine about 1.1 GiB on the
 * six-plate project, so deviceMemory <= 4 GB stays at one engine, below 8 GB at
 * two and 8 GB or more (or undefined, non-Chromium) takes the core limit.
 */
export function sliceEngines(plates: number, { cores, memoryGb, touch }: SliceEngineInputs): number {
  if (plates <= 1 || touch) return 1;
  const coreLimit = Math.max(1, Math.min(4, Math.floor(cores / 2)));
  const memoryLimit =
    memoryGb === undefined ? coreLimit : memoryGb <= 4 ? 1 : memoryGb < 8 ? Math.min(coreLimit, 2) : coreLimit;
  return Math.max(1, Math.min(plates, coreLimit, memoryLimit));
}
