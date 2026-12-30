import type { OptionValue } from "@ares-slicer/wasm";
import { setProcessOverride } from "./processDraft";
import { invalidatedSlices, useApp } from "./store";

/**
 * Edits one process option; `undefined` or the project value drops the edit.
 * Any edit invalidates the current slice, as a config change does in
 * `Plater::on_config_change`.
 */
export function setOverride(key: string, value: OptionValue | undefined, original: unknown) {
  const process = useApp.getState().presetSelection?.process;
  if (process) {
    setProcessOverride(process, key, value, original);
    return;
  }
  useApp.setState(({ overrides, slice }) => {
    const next = { ...overrides };
    if (value === undefined || JSON.stringify(value) === JSON.stringify(original)) delete next[key];
    else next[key] = value;
    return { overrides: next, ...invalidatedSlices(slice) };
  });
}
export function resetOverrides() {
  useApp.setState(({ presetSelection, slice }) => ({
    ...(presetSelection?.process ? { processDraft: {} } : { overrides: {} }),
    ...(presetSelection?.printer ? { printerDraft: {} } : {}),
    ...(presetSelection?.filaments.length ? { filamentDrafts: {} } : {}),
    ...invalidatedSlices(slice),
  }));
}
