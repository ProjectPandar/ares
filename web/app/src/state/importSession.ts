import type { PlaterSession } from "@ares-slicer/wasm";
import { keepNozzleCount } from "./nozzleCount";
import { useApp } from "./store";

let importGeneration = 0;
let stepImports = 0;

/** Starts a new session-import generation and returns a predicate for whether it is still latest. */
export function beginSessionImport(): () => boolean {
  const token = ++importGeneration;
  return () => token === importGeneration;
}

/** Invalidates any in-flight session import so its late result cannot overwrite a newer state. */
export function cancelSessionImports() {
  importGeneration += 1;
}

/** Transfers nozzle stats from `previous` when requested and always frees `previous` afterward. */
export async function handOffPreviousSession(
  plater: PlaterSession | null,
  previous: PlaterSession | null,
  keepNozzle: boolean,
) {
  try {
    if (plater && keepNozzle) await keepNozzleCount(plater, previous);
  } finally {
    void previous?.free();
  }
}

export async function openStepImport(file: File) {
  try {
    const bytes = new Uint8Array(await file.arrayBuffer());
    useApp.setState({ stepImport: { id: ++stepImports, name: file.name, bytes }, loadError: undefined });
  } catch (error) {
    useApp.setState({ loadError: (error as Error).message });
  }
}
