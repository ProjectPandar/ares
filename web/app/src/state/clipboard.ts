import type { InstanceKey } from "@ares-slicer/wasm";
import type { FilamentSelection } from "./filamentAssignment";
import { applyLayout } from "./plates";
import { selectedVolumeTriples } from "./selection";
import { useApp, type AppState } from "./store";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

/**
 * The selected whole instances as `(object, instance)` pairs in scene order. An object row
 * selects every instance of the object (Selection::add_object); an instance row selects just
 * that instance. Empty for a part selection, whose volumes are not whole instances.
 */
export function selectedInstanceKeys(
  state: Pick<AppState, "scene" | "filamentSelection"> = useApp.getState(),
): InstanceKey[] {
  const { scene, filamentSelection } = state;
  if (!scene || filamentSelection.length === 0 || filamentSelection.some((target) => target.volume !== undefined))
    return [];
  const keys: [number, number][] = [];
  for (const target of filamentSelection) {
    const object = scene.objects.findIndex(({ id }) => id === target.object);
    if (object < 0) continue;
    const count = scene.objects[object].instances.length;
    if (target.instance !== undefined) {
      if (target.instance >= 0 && target.instance < count) keys.push([object, target.instance]);
    } else {
      for (let instance = 0; instance < count; instance++) keys.push([object, instance]);
    }
  }
  keys.sort((left, right) => left[0] - right[0] || left[1] - right[1]);
  return keys.filter((key, index) => index === 0 || key[0] !== keys[index - 1][0] || key[1] !== keys[index - 1][1]);
}

/** Every instance of the object at scene index `object`. */
export function objectInstanceKeys(object: number, state: Pick<AppState, "scene"> = useApp.getState()): InstanceKey[] {
  const count = state.scene?.objects[object]?.instances.length ?? 0;
  return Array.from({ length: count }, (_, instance): [number, number] => [object, instance]);
}

/** `Selection::get_mode() == Instance`: no selected volume rows (an empty selection is Instance). */
export const instanceSelection = (targets: readonly FilamentSelection[]) =>
  targets.every((target) => target.volume === undefined);

export const canCopyObjects = (state: AppState = useApp.getState()) =>
  state.plater !== null && state.slice.status !== "slicing" && selectedInstanceKeys(state).length > 0;

export const canPasteClipboard = (state: AppState = useApp.getState()) =>
  state.plater !== null &&
  state.clipboardKind === "objects" &&
  state.slice.status !== "slicing" &&
  instanceSelection(state.filamentSelection);

export const canCloneObjects = (state: AppState = useApp.getState()) =>
  state.plater !== null && state.slice.status !== "slicing" && selectedInstanceKeys(state).length > 0;

export const canDeleteSelection = (state: AppState = useApp.getState()) =>
  state.plater !== null &&
  state.slice.status !== "slicing" &&
  state.scene !== null &&
  selectedVolumeTriples(state.scene, state.filamentSelection).length > 0;

function selectObjects(ids: readonly number[]) {
  useApp.setState({
    selectedObject: ids.at(-1) ?? null,
    selectedInstance: null,
    filamentSelection: ids.map((object) => ({ object })),
  });
}

// Worker messages run in order; queuing the UI follow-up keeps each selection and `before`
// snapshot read after the previous answer, as Native's synchronous clipboard does.
let clipboardQueue: Promise<void> = Promise.resolve();
function serialize(task: () => Promise<void>): Promise<void> {
  const run = clipboardQueue.then(task);
  clipboardQueue = run.then(
    () => undefined,
    () => undefined,
  );
  return run;
}

/**
 * Names the clipboard's kind at the key press instead of when the queued copy starts, so a Paste pressed right
 * after it is available. Returns the undo for a copy that does not happen.
 */
function claimClipboard() {
  const previous = useApp.getState().clipboardKind;
  useApp.setState({ clipboardKind: "objects" });
  return () => {
    if (useApp.getState().clipboardKind === "objects") useApp.setState({ clipboardKind: previous });
  };
}

/** `Plater::copy_selection_to_clipboard`: no snapshot; a successful copy fills the clipboard. */
export function copyObjects(selection?: readonly InstanceKey[]) {
  const release = claimClipboard();
  return serialize(async () => {
    const state = useApp.getState();
    const keys = selection ?? selectedInstanceKeys(state);
    if (!state.plater || state.slice.status === "slicing" || keys.length === 0) return release();
    try {
      await state.plater.copySelection(keys);
    } catch (error) {
      if (useApp.getState().plater === state.plater) release();
      throw error;
    }
  });
}

/** `Plater::cut_selection_to_clipboard`: one "Cut Selected Objects" snapshot, copy, erase; selection clears. */
export function cutObjects(selection?: readonly InstanceKey[]) {
  const release = claimClipboard();
  return serialize(async () => {
    const state = useApp.getState();
    const { plater, currentPlate } = state;
    const keys = selection ?? selectedInstanceKeys(state);
    if (!plater || state.slice.status === "slicing" || keys.length === 0) return release();
    takeSnapshot("Cut Selected Objects");
    try {
      const layout = await plater.cutSelection(keys);
      if (useApp.getState().plater !== plater) return;
      useApp.setState({
        selectedObject: null,
        selectedInstance: null,
        filamentSelection: [],
      });
      applyLayout(layout, currentPlate);
    } catch (error) {
      if (useApp.getState().plater === plater) {
        release();
        await discardSnapshot();
      }
      throw error;
    }
  });
}

/** `Plater::paste_from_clipboard`: one "Paste From Clipboard" snapshot; pasted objects become the selection. */
export function pasteClipboard() {
  return serialize(async () => {
    const state = useApp.getState();
    if (!canPasteClipboard(state)) return;
    const { plater, scene, currentPlate } = state;
    const before = new Set(scene?.objects.map(({ id }) => id) ?? []);
    takeSnapshot("Paste From Clipboard");
    try {
      const layout = await plater!.pasteClipboard();
      const refreshed = await plater!.scene();
      if (useApp.getState().plater !== plater) return;
      applyLayout(layout, currentPlate, refreshed.objects, refreshed);
      selectObjects(refreshed.objects.filter(({ id }) => !before.has(id)).map(({ id }) => id));
    } catch (error) {
      if (useApp.getState().plater === plater) await discardSnapshot();
      throw error;
    }
  });
}

/** Clone through the dialog/shortcut: one "Selection-clone" snapshot around copy + count pastes. */
export function cloneObjects(selection?: readonly InstanceKey[], count = 1, arrangeAfter = false) {
  return serialize(async () => {
    const state = useApp.getState();
    const keys = selection ?? selectedInstanceKeys(state);
    const { plater, currentPlate, arrange, scene, slice } = state;
    if (!plater || !scene || slice.status === "slicing" || keys.length === 0) return;
    const settings = arrange?.settings ?? (await plater.arrangeSettings()).defaults;
    if (useApp.getState().plater !== plater) return;
    const before = new Set(scene.objects.map(({ id }) => id));
    takeSnapshot("Selection-clone");
    try {
      const layout = await plater.cloneObjects(keys, count, arrangeAfter, settings);
      const refreshed = await plater.scene();
      if (useApp.getState().plater !== plater) return;
      applyLayout(layout, currentPlate, refreshed.objects, refreshed);
      useApp.setState({ clipboardKind: "objects" });
      selectObjects(refreshed.objects.filter(({ id }) => !before.has(id)).map(({ id }) => id));
    } catch (error) {
      if (useApp.getState().plater === plater) await discardSnapshot();
      throw error;
    }
  });
}

/** The Edit menu's "Delete Selected", ObjectMenu Delete and Delete key: expanded part triples. */
export function deleteSelection() {
  return serialize(async () => {
    const state = useApp.getState();
    if (!canDeleteSelection(state) || !state.scene) return;
    const { plater, currentPlate, scene } = state;
    if (!plater) return;
    const selection = selectedVolumeTriples(scene, state.filamentSelection);
    if (selection.length === 0) return;
    takeSnapshot("Delete Selected Objects");
    try {
      const { layout } = await plater.deleteSelection(selection);
      if (useApp.getState().plater !== plater) return;
      useApp.setState({ selectedObject: null, selectedInstance: null, filamentSelection: [] });
      applyLayout(layout, currentPlate);
    } catch (error) {
      if (useApp.getState().plater === plater) await discardSnapshot();
      throw error;
    }
  });
}
