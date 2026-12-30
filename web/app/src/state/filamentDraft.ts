import type { OptionValue } from "@ares-slicer/wasm";
import { invalidatedSlices, useApp } from "./store";

/** One edited Filament tab option; `undefined` or the original value reverts it. */
export function setFilamentOverride(name: string, key: string, value: OptionValue | undefined, original: unknown) {
  const current = useApp.getState();
  const drafts = { ...current.filamentDrafts };
  const next = { ...(drafts[name] ?? {}) };
  if (value === undefined || JSON.stringify(value) === JSON.stringify(original)) delete next[key];
  else next[key] = value;
  if (Object.keys(next).length === 0) delete drafts[name];
  else drafts[name] = next;
  if (JSON.stringify(drafts) === JSON.stringify(current.filamentDrafts)) return;
  useApp.setState(({ slice }) => ({ filamentDrafts: drafts, ...invalidatedSlices(slice) }));
}

export function resetFilamentDraft(name?: string) {
  useApp.setState(({ filamentDrafts, slice }) => {
    if (!name) return { filamentDrafts: {}, ...invalidatedSlices(slice) };
    const next = { ...filamentDrafts };
    delete next[name];
    return { filamentDrafts: next, ...invalidatedSlices(slice) };
  });
}
