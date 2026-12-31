import type { OptionValue } from "@ares-slicer/wasm";
import { recalculateAfterOptionEdit } from "./flushingVolumes";
import { invalidatedSlices, useApp } from "./store";

const LONG_RETRACTION = "long_retractions_when_cut";

/** One edited printer option; `undefined` or the saved value reverts it. */
export function setPrinterOverride(key: string, value: OptionValue | undefined, original: unknown) {
  const { printerDraft, slice } = useApp.getState();
  const next = { ...printerDraft };
  if (value === undefined || JSON.stringify(value) === JSON.stringify(original)) delete next[key];
  else next[key] = value;
  if (JSON.stringify(next) === JSON.stringify(printerDraft)) return;
  useApp.setState({ printerDraft: next, ...invalidatedSlices(slice) });
  if (key === LONG_RETRACTION) void recalculateAfterOptionEdit();
}

export function resetPrinterDraft() {
  const had = Boolean(useApp.getState().printerDraft[LONG_RETRACTION]);
  useApp.setState(({ printerDraft, slice }) => {
    if (!Object.keys(printerDraft).length) return {};
    return { printerDraft: {}, ...invalidatedSlices(slice) };
  });
  if (had) void recalculateAfterOptionEdit();
}
