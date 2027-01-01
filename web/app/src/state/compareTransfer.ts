import type { PresetKind } from "@ares-slicer/wasm";
import { presetCatalog } from "./presetCatalog";
import { selectFilament, selectPrinter, selectProcess } from "./presets";
import { overrideTokens } from "./presetSlice";
import { invalidatedSlices, useApp } from "./store";
import { overridesFromConfig } from "./unsavedChanges";

export interface CompareTransferRequest {
  kind: PresetKind;
  left: string;
  right: string;
  options: string[];
}

const selectedName = (
  kind: PresetKind,
  selection: NonNullable<ReturnType<typeof useApp.getState>["presetSelection"]>,
  filamentSlot = 0,
) =>
  kind === "machine"
    ? selection.printer
    : kind === "process"
      ? (selection.process ?? "")
      : (selection.filaments[filamentSlot] ?? selection.filaments[0] ?? "");

const draftFor = (kind: PresetKind, state: ReturnType<typeof useApp.getState>, name: string) =>
  kind === "machine"
    ? state.printerDraft
    : kind === "process"
      ? state.processDraft
      : (state.filamentDrafts[name] ?? {});

/** `Tab::transfer_options` (`Tab.cpp:8235-8261`): copy ticked whole options from left to right. */
export async function transferCompareValues(requests: readonly CompareTransferRequest[], filamentSlot = 0) {
  for (const request of requests) {
    if (request.options.length > 0) await transferOne(request, filamentSlot);
  }
}

async function transferOne({ kind, left, right, options }: CompareTransferRequest, filamentSlot: number) {
  const state = useApp.getState();
  const selection = state.presetSelection;
  if (!selection) return;
  const active = selectedName(kind, selection, filamentSlot);
  const leftDraft = left === active ? draftFor(kind, state, left) : {};
  const rightDraft = right === active ? draftFor(kind, state, right) : {};
  const leftTokens = Object.keys(leftDraft).length > 0 ? await overrideTokens(leftDraft) : {};
  const rightTokens = Object.keys(rightDraft).length > 0 ? await overrideTokens(rightDraft) : {};
  const catalog = await presetCatalog();
  const config = await catalog.presetTransferOptions(kind, left, leftTokens, right, rightTokens, options);
  const overrides = await overridesFromConfig(kind, right, config);
  if (kind === "machine") {
    for (const key of ["printer_extruder_id", "printer_extruder_variant"]) {
      const value = overrides[key];
      if (Array.isArray(value)) overrides[key] = value.map(String);
    }
  }
  if (kind === "process") {
    if (selection.process !== right) await selectProcess(right);
    const current = useApp.getState();
    if (current.presetSelection?.process !== right) return;
    useApp.setState(({ slice }) => ({ processDraft: overrides, ...invalidatedSlices(slice) }));
  } else if (kind === "filament") {
    if (selection.filaments[filamentSlot] !== right) await selectFilament(filamentSlot, right);
    const current = useApp.getState();
    if (current.presetSelection?.filaments[filamentSlot] !== right) return;
    const drafts = { ...current.filamentDrafts };
    if (Object.keys(overrides).length === 0) delete drafts[right];
    else drafts[right] = overrides;
    useApp.setState(({ slice }) => ({ filamentDrafts: drafts, ...invalidatedSlices(slice) }));
  } else {
    if (selection.printer !== right) await selectPrinter(right, undefined, true);
    const current = useApp.getState();
    if (current.presetSelection?.printer !== right) return;
    useApp.setState(({ slice }) => ({ printerDraft: overrides, ...invalidatedSlices(slice) }));
  }
}
