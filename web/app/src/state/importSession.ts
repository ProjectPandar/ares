import type { CadImportOptions, PlaterSession } from "@ares-slicer/wasm";
import { keepNozzleCount } from "./nozzleCount";
import { useApp } from "./store";

let importGeneration = 0;
let stepImports = 0;
let pendingStep: ((options: CadImportOptions | null) => void) | null = null;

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

export async function openStepImport(file: File, add = false, snapshot?: string): Promise<CadImportOptions | null> {
  try {
    const bytes = new Uint8Array(await file.arrayBuffer());
    return await new Promise<CadImportOptions | null>((resolve) => {
      pendingStep = resolve;
      useApp.setState({
        stepImport: { id: ++stepImports, name: file.name, bytes, add, snapshot },
        loadError: undefined,
      });
    });
  } catch (error) {
    useApp.setState({ loadError: (error as Error).message });
    return null;
  }
}

export function resolveStepImport(options: CadImportOptions) {
  const resolve = pendingStep;
  pendingStep = null;
  useApp.setState({ stepImport: null });
  resolve?.(options);
}

export function cancelStepImport(id?: number) {
  if (id !== undefined && useApp.getState().stepImport?.id !== id) return;
  const resolve = pendingStep;
  pendingStep = null;
  useApp.setState({ stepImport: null });
  resolve?.(null);
}

export function substitutionsWarning(keys: readonly string[] | undefined) {
  if (!keys?.length) return undefined;
  return `Some 3MF settings were replaced while opening this project:\n${keys.map((key) => `- ${key}`).join("\n")}`;
}

/** Plater.cpp:9474-9479: the warning text of a project's invalid values, if any. */
export function invalidValuesWarning(values: Record<string, string>) {
  const entries = Object.entries(values);
  if (entries.length === 0) return undefined;
  const lines = entries.map(([key, message]) => `-${key}: ${message}\n`).join("");
  return `Invalid values found in the 3MF:\n${lines}\nPlease correct them in the Param tabs`;
}
