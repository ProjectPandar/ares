import type { OptionValue } from "@ares-slicer/wasm";
import { invalidatedSlices, useApp } from "./store";

/** One edited Filament tab option; `undefined` or the original value reverts it. */
export function setFilamentOverride(key: string, value: OptionValue | undefined, original: unknown) {
  const next = { ...useApp.getState().filamentDraft };
  if (value === undefined || JSON.stringify(value) === JSON.stringify(original)) delete next[key];
  else next[key] = value;
  if (JSON.stringify(next) === JSON.stringify(useApp.getState().filamentDraft)) return;
  useApp.setState(({ slice }) => ({ filamentDraft: next, ...invalidatedSlices(slice) }));
}

export function resetFilamentDraft() {
  useApp.setState(({ slice }) => ({ filamentDraft: {}, ...invalidatedSlices(slice) }));
}
