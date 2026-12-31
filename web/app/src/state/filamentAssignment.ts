import type {
  FilamentSlotEdit,
  FilamentSlots,
  FilamentTarget,
  OptionValue,
  ProjectSettings,
  Scene,
} from "@ares-slicer/wasm";
import { reconcileFilamentSelectors } from "../sidebar/dynamicFilamentList";
import { filamentNames, stringList } from "../sidebar/options";
import { applyLayout } from "./plates";
import { setSelectionOrigin, type SelectionOrigin } from "./selection";
import { setSelectionMode } from "./selectionMode";
import { useApp, type PresetSelection } from "./store";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

export type FilamentSelection = FilamentTarget & { instance?: number };

export function filamentPalette(
  selection: PresetSelection | null,
  settings: ProjectSettings | null,
  project?: FilamentSlots,
) {
  if (project?.edited) return project.slots.map(({ colour }) => colour);
  return selection?.filamentProject?.filament_colour ?? stringList(settings?.filament, "filament_colour");
}

export function activeFilamentNames(selection: PresetSelection | null, scene: Scene | null) {
  if (scene?.filamentSlots?.edited) return scene.filamentSlots.slots.map(({ preset }) => preset);
  return selection?.filaments ?? filamentNames(scene?.settings ?? null);
}

/**
 * A slot edit. None takes a snapshot (Add/Delete/Merge, Plater.cpp:5826-5895; the colour, PresetComboBoxes.cpp:1629-1663;
 * the flushing volumes, WipeTowerDialog.cpp:273-290; Add/Edit Mixed, Plater.cpp:5042-5343), so none is an undo step.
 */
export async function editFilamentSlots(edit: FilamentSlotEdit) {
  const { plater, currentPlate, scene, presetSelection, processBaseValues } = useApp.getState();
  if (!plater) return;
  const presetDraft = Boolean(presetSelection?.process);
  const baseValues = presetDraft
    ? processBaseValues && presetSelection?.process && processBaseValues.process === presetSelection.process
      ? processBaseValues.values
      : {}
    : scene?.settings
      ? { ...scene.settings.project, ...scene.settings.process }
      : {};
  const layout = await plater.editFilamentSlots(edit);
  if (useApp.getState().plater !== plater) return;
  applyLayout(layout, currentPlate);
  const removedSlot = edit.kind === "delete" ? edit.slot : edit.kind === "merge" ? edit.source : undefined;
  reconcileFilamentMap(baseValues, layout.filamentSlots.slots, removedSlot, presetDraft);
}

/**
 * Recomputes the active selector overrides after a slot edit or a preset/count change.
 * Project tabs normalize against the project process config; preset edits normalize against
 * the chosen preset's composed values (`ProcessSettings`'s `values`).
 */
function reconcileFilamentMap(
  baseValues: Record<string, unknown>,
  slots: readonly ({ isMixed: boolean } | { mixed: boolean })[],
  removedSlot: number | undefined,
  presetDraft: boolean,
) {
  const state = useApp.getState();
  const active = (presetDraft ? state.processDraft : state.overrides) as Record<string, unknown>;
  const result = reconcileFilamentSelectors({
    overrides: active,
    baseValues,
    slots,
    removedSlot,
  });
  if (!result.changed) return;
  const overrides = result.overrides as Record<string, OptionValue>;
  if (presetDraft) useApp.setState({ processDraft: overrides });
  else useApp.setState({ overrides });
}

/** Reset invalid/mixed selector overrides against the current slot list. */
export function normalizeFilamentSelectors(
  baseValues: Record<string, unknown>,
  slots: readonly ({ isMixed: boolean } | { mixed: boolean })[],
) {
  reconcileFilamentMap(baseValues, slots, undefined, Boolean(useApp.getState().presetSelection?.process));
}

/** Color Painting's Remap (`remap_filament_assignments`) under its one snapshot. */
export async function remapFilaments(object: number, targets: readonly number[]) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  takeSnapshot("Remap filament assignments", true);
  try {
    const layout = await plater.remapFilaments(object, targets);
    if (useApp.getState().plater === plater) applyLayout(layout, currentPlate);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

export function sameTarget(a: FilamentSelection, b: FilamentSelection) {
  return a.object === b.object && a.volume === b.volume && a.instance === b.instance;
}

export function chooseFilamentTarget(
  target: FilamentSelection,
  mode: "select" | "toggle" | "context",
  origin: SelectionOrigin = "canvas",
) {
  setSelectionOrigin(origin);
  const previous = useApp.getState().filamentSelection;
  const index = previous.findIndex((item) => sameTarget(item, target));
  if (mode === "context" && index !== -1) return;
  if (mode === "toggle" && target.volume !== undefined) {
    const previousParts = previous.filter((item) => item.volume !== undefined);
    if (
      previousParts.length > 0 &&
      previousParts.every((item) => item.object === previousParts[0].object) &&
      previousParts[0].object !== target.object
    ) {
      const active = previousParts.at(-1);
      setSelectionMode("volume");
      useApp.setState({
        filamentSelection: previousParts,
        selectedObject: active?.object ?? null,
        selectedInstance: active?.instance ?? null,
        objectInfoLoad: null,
        layerRangeSelection: null,
        layerRangeHint: null,
        optionJump: null,
      });
      return;
    }
  }
  const targets =
    mode === "toggle" ? (index === -1 ? [...previous, target] : previous.filter((_, i) => i !== index)) : [target];
  const active = targets.at(-1);
  setSelectionMode(active?.volume !== undefined ? "volume" : "instance");
  useApp.setState({
    filamentSelection: targets,
    selectedObject: active?.object ?? null,
    selectedInstance: active?.instance ?? null,
    objectInfoLoad: null,
    layerRangeSelection: null,
    layerRangeHint: null,
    optionJump: null,
  });
}

export async function assignFilament(
  choice: { targets: readonly FilamentTarget[] } | { cell: FilamentTarget },
  slot: number,
) {
  const { plater, presetSelection, scene, currentPlate } = useApp.getState();
  if (!plater) return;
  const count = activeFilamentNames(presetSelection, scene).length;
  takeSnapshot();
  try {
    const layout = await ("cell" in choice
      ? plater.setFilamentCell(choice.cell, slot, count)
      : plater.setFilament(choice.targets, slot, count));
    if (useApp.getState().plater === plater) applyLayout(layout, currentPlate);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}
