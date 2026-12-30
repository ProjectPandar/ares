import type { OptionValue } from "@ares-slicer/wasm";
import { setProcessOverride } from "./processDraft";
import { invalidatedSlices, useApp } from "./store";

/**
 * Edits one process option; `undefined` or the project value drops the edit.
 * Any edit invalidates the current slice, as a config change does in
 * `Plater::on_config_change`.
 */
export function setOverride(key: string, value: OptionValue | undefined, original: unknown) {
  const { presetSelection, overrides } = useApp.getState();
  if (presetSelection?.process) {
    setProcessOverride(presetSelection.process, key, value, original);
    return;
  }
  const next = { ...overrides };
  if (value === undefined || JSON.stringify(value) === JSON.stringify(original)) delete next[key];
  else next[key] = value;
  if (next[key] === overrides[key] || (next[key] === undefined && overrides[key] === undefined)) return;
  useApp.setState(({ slice }) => ({ overrides: next, ...invalidatedSlices(slice) }));
}

export function resetOverrides() {
  const { presetSelection } = useApp.getState();
  useApp.setState(({ slice }) => ({
    ...(presetSelection?.process ? { processDraft: {} } : { overrides: {} }),
    ...(presetSelection?.printer ? { printerDraft: {} } : {}),
    ...(presetSelection?.filaments.length ? { filamentDrafts: {} } : {}),
    ...invalidatedSlices(slice),
  }));
}
