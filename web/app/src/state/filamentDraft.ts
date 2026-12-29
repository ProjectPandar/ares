import type { OptionValue } from "@ares-slicer/wasm";
import { invalidatedSlices, useApp } from "./store";

/** One edited Filament tab option; `undefined` or the original value reverts it. */
export function setFilamentOverride(name: string, key: string, value: OptionValue | undefined, original: unknown) {
  const current = useApp.getState();
  const next = current.filamentDraftName === name && current.filamentDraftName ? { ...current.filamentDraft } : {};
  if (value === undefined || JSON.stringify(value) === JSON.stringify(original)) delete next[key];
  else next[key] = value;
  const empty = Object.keys(next).length === 0;
  if (current.filamentDraftName === name && JSON.stringify(next) === JSON.stringify(current.filamentDraft)) return;
  useApp.setState(({ slice }) => ({
    filamentDraft: empty ? {} : next,
    filamentDraftName: empty ? "" : name,
    ...invalidatedSlices(slice),
  }));
}

export function resetFilamentDraft() {
  useApp.setState(({ slice }) => ({ filamentDraft: {}, filamentDraftName: "", ...invalidatedSlices(slice) }));
}
