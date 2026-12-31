import type { OptionValue } from "@ares-slicer/wasm";
import { recalculateAfterOptionEdit } from "./flushingVolumes";
import { setProcessOverride } from "./processDraft";
import { invalidatedSlices, useApp } from "./store";

/** The options of the project config (PresetBundle.cpp:328-362) that the plater panels edit; no process option. */
const PROJECT_OPTIONS = new Set(["curr_bed_type", "nozzle_volume_type", "filament_map_mode", "filament_map"]);

export function processEdits(overrides: Readonly<Record<string, OptionValue>>) {
  return Object.keys(overrides).filter((key) => !PROJECT_OPTIONS.has(key));
}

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
  const { presetSelection, printerDraft, filamentDrafts } = useApp.getState();
  const had =
    Boolean(printerDraft.long_retractions_when_cut) ||
    Object.values(filamentDrafts).some((draft) => Boolean(draft.filament_long_retractions_when_cut));
  useApp.setState(({ slice, overrides }) => ({
    ...(presetSelection?.process
      ? { processDraft: {} }
      : { overrides: Object.fromEntries(Object.entries(overrides).filter(([key]) => PROJECT_OPTIONS.has(key))) }),
    ...(presetSelection?.printer ? { printerDraft: {} } : {}),
    ...(presetSelection?.filaments.length ? { filamentDrafts: {} } : {}),
    ...invalidatedSlices(slice),
  }));
  if (had) void recalculateAfterOptionEdit();
}
