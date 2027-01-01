import type { OptionValue } from "@ares-slicer/wasm";
import { invalidatedSlices, useApp } from "./store";

/** One edited printer option; `undefined` or the saved value reverts it. */
export function setPrinterOverride(key: string, value: OptionValue | undefined, original: unknown) {
  const { printerDraft, slice } = useApp.getState();
  const next = { ...printerDraft };
  if (value === undefined || JSON.stringify(value) === JSON.stringify(original)) delete next[key];
  else next[key] = value;
  if (JSON.stringify(next) === JSON.stringify(printerDraft)) return;
  useApp.setState({ printerDraft: next, ...invalidatedSlices(slice) });
}

/** Writes several printer options in one state change; values equal to the saved preset revert. */
export function setPrinterOverrides(
  values: Readonly<Record<string, OptionValue | undefined>>,
  originals: Readonly<Record<string, unknown>>,
) {
  const { printerDraft, slice } = useApp.getState();
  const next = { ...printerDraft };
  for (const [key, value] of Object.entries(values)) {
    if (value === undefined || JSON.stringify(value) === JSON.stringify(originals[key])) delete next[key];
    else next[key] = value;
  }
  if (JSON.stringify(next) === JSON.stringify(printerDraft)) return;
  useApp.setState({ printerDraft: next, ...invalidatedSlices(slice) });
}

export function resetPrinterDraft() {
  useApp.setState(({ printerDraft, slice }) => {
    if (!Object.keys(printerDraft).length) return {};
    return { printerDraft: {}, ...invalidatedSlices(slice) };
  });
}
