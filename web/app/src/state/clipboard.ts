import { CutPartError, type InstanceKey, type PlaterSession, type Scene, type VolumeKey } from "@ares-slicer/wasm";
import { applyLayout } from "./plates";
import { copySelectedRanges, pasteRows } from "./settingsClipboard";
import { useApp, type AppState } from "./store";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

const sameInstance = (a: readonly number[], b: readonly number[]) => a[0] === b[0] && a[1] === b[1];

/**
 * The instances `parts` make up when they are whole objects or one object's whole instances, which
 * `Selection::update_type` (Selection.cpp:2309-2449) turns into an Instance selection.
 */
function wholeInstances(scene: Scene, parts: readonly VolumeKey[]): InstanceKey[] {
  const keys = parts.filter((part, index) => index === 0 || !sameInstance(part, parts[index - 1]));
  const objects = [...new Set(keys.map(([object]) => object))];
  const whole = keys.every(
    (key) => parts.filter((part) => sameInstance(part, key)).length === scene.objects[key[0]].volumes.length,
  );
  const instances = objects.reduce((sum, object) => sum + scene.objects[object].instances.length, 0);
  return whole && (objects.length === 1 || instances === keys.length)
    ? keys.map(([object, instance]) => [object, instance] as const)
    : [];
}

/**
 * The selected whole instances as `(object, instance)` pairs in scene order. An object row
 * selects every instance of the object (Selection::add_object); an instance row selects just
 * that instance; part rows that make up whole instances select those.
 */
export function selectedInstanceKeys(
  state: Pick<AppState, "scene" | "filamentSelection"> = useApp.getState(),
): InstanceKey[] {
  const { scene, filamentSelection } = state;
  if (!scene) return [];
  if (filamentSelection.some((target) => target.volume !== undefined))
    return wholeInstances(scene, selectedPartRows(state));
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

/** The selected part rows as `(object, instance, volume)` triples; empty with another row selected. */
function selectedPartRows(state: Pick<AppState, "scene" | "filamentSelection">): VolumeKey[] {
  const { scene, filamentSelection } = state;
  if (!scene || filamentSelection.length === 0 || filamentSelection.some((target) => target.volume === undefined))
    return [];
  const targets: [number, number, number][] = [];
  for (const target of filamentSelection) {
    const object = scene.objects.findIndex(({ id }) => id === target.object);
    if (object < 0) continue;
    const volume = scene.objects[object].volumes.findIndex(({ id }) => id === target.volume);
    if (volume < 0) continue;
    targets.push([object, target.instance ?? 0, volume]);
  }
  targets.sort((left, right) => left[0] - right[0] || left[1] - right[1] || left[2] - right[2]);
  return targets.filter(
    (key, index) =>
      index === 0 ||
      key[0] !== targets[index - 1][0] ||
      key[1] !== targets[index - 1][1] ||
      key[2] !== targets[index - 1][2],
  );
}

/** The selected parts; empty when they make up whole instances. */
function selectedParts(state: Pick<AppState, "scene" | "filamentSelection">): VolumeKey[] {
  return selectedInstanceKeys(state).length > 0 ? [] : selectedPartRows(state);
}

/** Every instance of the object at scene index `object`. */
export function objectInstanceKeys(object: number, state: Pick<AppState, "scene"> = useApp.getState()): InstanceKey[] {
  const count = state.scene?.objects[object]?.instances.length ?? 0;
  return Array.from({ length: count }, (_, instance): [number, number] => [object, instance]);
}

export const canCopySelection = (state: AppState = useApp.getState()) =>
  state.plater !== null &&
  state.slice.status !== "slicing" &&
  (selectedInstanceKeys(state).length > 0 || selectedParts(state).length > 0);

function pastePartDestination(state: Pick<AppState, "scene" | "filamentSelection">): [number, number] | null {
  const parts = selectedParts(state);
  if (parts.length > 0) {
    return parts.every(([object, instance]) => object === parts[0][0] && instance === parts[0][1])
      ? [parts[0][0], parts[0][1]]
      : null;
  }
  // Selection::get_instance_idx() is valid for a single object/instance, including an object row.
  const keys = selectedInstanceKeys(state);
  return keys.length === 1 ? [keys[0][0], keys[0][1]] : null;
}

export const canPasteClipboard = (state: AppState = useApp.getState()) => {
  if (state.plater === null || state.slice.status === "slicing") return false;
  if (!state.clipboardFilled && state.settingsCopied === null) return false;
  if (state.clipboardMode === "parts") return pastePartDestination(state) !== null;
  // `Selection::get_mode() == Instance`, which an empty selection also is.
  return selectedParts(state).length === 0;
};

export const canCloneObjects = (state: AppState = useApp.getState()) =>
  state.plater !== null && state.slice.status !== "slicing" && selectedInstanceKeys(state).length > 0;

export const canDeleteSelection = (state: AppState = useApp.getState()) =>
  state.plater !== null &&
  state.slice.status !== "slicing" &&
  (selectedInstanceKeys(state).length > 0 || selectedParts(state).length > 0);

function selectObjects(ids: readonly number[]) {
  useApp.setState({
    selectedObject: ids.at(-1) ?? null,
    selectedInstance: null,
    filamentSelection: ids.map((object) => ({ object })),
  });
}

function selectParts(targets: readonly { object: number; volume: number }[]) {
  useApp.setState({
    selectedObject: targets.at(-1)?.object ?? null,
    selectedInstance: null,
    filamentSelection: targets.map(({ object, volume }) => ({ object, volume })),
  });
}

function errorMessage(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}

// Worker messages run in order; queuing the UI follow-up keeps each selection and `before`
// snapshot read after the previous answer, as Native's synchronous clipboard does.
let clipboardQueue: Promise<void> = Promise.resolve();
export function serialize(task: () => Promise<void>): Promise<void> {
  const run = clipboardQueue.then(task);
  clipboardQueue = run.then(
    () => undefined,
    () => undefined,
  );
  return run;
}

/** Reads the model again after a part deletion: a refusal can follow parts already deleted. */
async function refreshScene(plater: PlaterSession, currentPlate: number) {
  const [layout, refreshed] = await Promise.all([plater.layout(), plater.scene()]);
  if (useApp.getState().plater === plater) applyLayout(layout, currentPlate, refreshed.objects, refreshed);
}

/** Shows why a part stays, or asks what to do with the cut it belongs to. */
function showRefusal(error: unknown) {
  if (error instanceof CutPartError) {
    const { id, volumes } = useApp.getState().scene!.objects[error.object];
    const { isCutConnector, type } = volumes[error.volume];
    const part = isCutConnector ? "connector" : type === "ModelPart" ? "solid" : "negative";
    useApp.setState({ cutPrompt: { object: id, part } });
  } else {
    useApp.setState({ splitMessage: errorMessage(error) });
  }
}

/** A copy of objects or parts, which forgets copied settings and ranges (`ObjectList::copy_to_clipboard`). */
const filled = (clipboardMode: AppState["clipboardMode"]) => ({
  clipboardFilled: true,
  clipboardMode,
  settingsCopied: null,
});

/** `Plater::copy_selection_to_clipboard`: no snapshot; a successful copy fills the clipboard. */
export function copyObjects(selection?: readonly InstanceKey[]) {
  return serialize(async () => {
    const state = useApp.getState();
    if (!state.plater || state.slice.status === "slicing") return;
    if (!selection) {
      if (await copySelectedRanges(state)) return;
      const parts = selectedParts(state);
      if (parts.length > 0) {
        await state.plater.copyParts(parts);
        useApp.setState(filled("parts"));
        return;
      }
    }
    const keys = selection ?? selectedInstanceKeys(state);
    if (keys.length === 0) return;
    await state.plater.copySelection(keys);
    useApp.setState(filled("objects"));
  });
}

/** `Plater::cut_selection_to_clipboard`: one "Cut Selected Objects" snapshot, copy, erase; selection clears. */
export function cutObjects(selection?: readonly InstanceKey[]) {
  return serialize(async () => {
    const state = useApp.getState();
    if (!state.plater || state.slice.status === "slicing") return;
    if (!selection) {
      // `ObjectList::cut_to_clipboard` copies.
      if (await copySelectedRanges(state)) return;
      const parts = selectedParts(state);
      if (parts.length > 0) {
        takeSnapshot("Cut Selected Objects");
        try {
          const layout = await state.plater.cutParts(parts);
          const refreshed = await state.plater.scene();
          useApp.setState({
            ...filled("parts"),
            selectedObject: null,
            selectedInstance: null,
            filamentSelection: [],
          });
          applyLayout(layout, state.currentPlate, refreshed.objects, refreshed);
        } catch (error) {
          useApp.setState(filled("parts"));
          await refreshScene(state.plater, state.currentPlate);
          showRefusal(error);
        }
        return;
      }
    }
    const keys = selection ?? selectedInstanceKeys(state);
    if (keys.length === 0) return;
    takeSnapshot("Cut Selected Objects");
    const layout = await state.plater.cutSelection(keys);
    useApp.setState({
      ...filled("objects"),
      selectedObject: null,
      selectedInstance: null,
      filamentSelection: [],
    });
    applyLayout(layout, state.currentPlate);
  });
}

/** `Plater::paste_from_clipboard`: one "Paste From Clipboard" snapshot; pasted objects become the selection. */
export function pasteClipboard() {
  return serialize(async () => {
    const state = useApp.getState();
    if (!canPasteClipboard(state)) return;
    if (state.settingsCopied !== null) return pasteRows(state);
    const { plater, scene, currentPlate } = state;
    if (state.clipboardMode === "parts") {
      const [object, instance] = pastePartDestination(state)!;
      const before = new Set(scene?.objects.flatMap(({ volumes }) => volumes.map(({ id }) => id)) ?? []);
      takeSnapshot("Paste From Clipboard");
      try {
        const layout = await plater!.pasteParts(object, instance);
        const refreshed = await plater!.scene();
        if (useApp.getState().plater !== plater) return;
        applyLayout(layout, currentPlate, refreshed.objects, refreshed);
        selectParts(
          refreshed.objects.flatMap((item) =>
            item.volumes.filter(({ id }) => !before.has(id)).map(({ id }) => ({ object: item.id, volume: id })),
          ),
        );
      } catch (error) {
        await discardSnapshot();
        useApp.setState({ splitMessage: errorMessage(error) });
      }
      return;
    }
    const before = new Set(scene?.objects.map(({ id }) => id) ?? []);
    takeSnapshot("Paste From Clipboard");
    const layout = await plater!.pasteClipboard();
    const refreshed = await plater!.scene();
    applyLayout(layout, currentPlate, refreshed.objects, refreshed);
    selectObjects(refreshed.objects.filter(({ id }) => !before.has(id)).map(({ id }) => id));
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
    const before = new Set(scene.objects.map(({ id }) => id));
    takeSnapshot("Selection-clone");
    const layout = await plater.cloneObjects(keys, count, arrangeAfter, settings);
    const refreshed = await plater.scene();
    applyLayout(layout, currentPlate, refreshed.objects, refreshed);
    useApp.setState({ clipboardFilled: true, clipboardMode: "objects" });
    selectObjects(refreshed.objects.filter(({ id }) => !before.has(id)).map(({ id }) => id));
  });
}

/**
 * The object list's Delete/Backspace (`ObjectList::remove`, GUI_ObjectList.cpp:4660-4713): part rows go
 * one by one, so an object keeps a solid even with every part selected, and the object is selected after.
 */
export function deleteSelectedRows() {
  if (useApp.getState().filamentSelection.some(({ layers }) => layers !== undefined)) return Promise.resolve();
  if (selectedPartRows(useApp.getState()).length === 0) return deleteSelection();
  return serialize(async () => {
    const state = useApp.getState();
    const { plater, scene, currentPlate } = state;
    const parts = selectedPartRows(state);
    if (!plater || !scene || parts.length === 0 || state.slice.status === "slicing") return;
    takeSnapshot("Delete selected");
    let refusal: unknown;
    try {
      await plater.removeParts(parts);
    } catch (error) {
      // A single row's refusal comes before its snapshot.
      if (parts.length === 1) await discardSnapshot();
      refusal = error;
    }
    await refreshScene(plater, currentPlate);
    selectObjects([scene.objects[parts.at(-1)![0]].id]);
    if (refusal !== undefined) showRefusal(refusal);
  });
}

/** "Delete Selected" of the Edit menu and Delete of the part menu (`Selection::erase`). */
export function deleteSelection() {
  return serialize(async () => {
    const state = useApp.getState();
    if (!canDeleteSelection(state)) return;
    const { plater, currentPlate } = state;
    if (!plater) return;
    const parts = selectedParts(state);
    if (parts.length > 0) {
      takeSnapshot("Delete selected");
      try {
        const layout = await plater.deleteVolumes(parts);
        const refreshed = await plater.scene();
        useApp.setState({ selectedObject: null, selectedInstance: null, filamentSelection: [] });
        applyLayout(layout, currentPlate, refreshed.objects, refreshed);
      } catch (error) {
        await refreshScene(plater, currentPlate);
        showRefusal(error);
      }
      return;
    }
    const selection = selectedInstanceKeys(state);
    if (selection.length === 0) return;
    takeSnapshot("Delete selected");
    const layout = await plater.deleteSelection(selection);
    useApp.setState({ selectedObject: null, selectedInstance: null, filamentSelection: [] });
    applyLayout(layout, currentPlate);
  });
}
