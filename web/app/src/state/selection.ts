import type { Scene } from "@ares-slicer/wasm";
import type { FilamentSelection } from "./filamentAssignment";
import { setSelectionMode } from "./selectionMode";
import { useApp, type AppState } from "./store";
import { takeSnapshot } from "./undoRedo";

/** `Selection::get_volume_idxs_from_plate` for one plate, as web selection targets. */
function plateTargets(scene: Scene, plateIndex: number): FilamentSelection[] {
  const plate = scene.plates[plateIndex];
  if (!plate) return [];
  const onPlate = new Map<number, Set<number>>();
  for (const [objectId, instanceId] of plate.instances) {
    const objectIndex = scene.objects.findIndex(({ id }) => id === objectId);
    if (objectIndex < 0) continue;
    const instanceIndex = scene.objects[objectIndex].instances.findIndex(
      ({ id }) => id[0] === objectId && id[1] === instanceId,
    );
    if (instanceIndex < 0) continue;
    const instances = onPlate.get(objectIndex) ?? new Set<number>();
    instances.add(instanceIndex);
    onPlate.set(objectIndex, instances);
  }
  const targets: FilamentSelection[] = [];
  for (const [objectIndex, object] of scene.objects.entries()) {
    const instances = onPlate.get(objectIndex);
    if (!instances?.size) continue;
    if (instances.size === object.instances.length) {
      targets.push({ object: object.id });
    } else {
      for (const instance of [...instances].sort((a, b) => a - b)) {
        targets.push({ object: object.id, instance });
      }
    }
  }
  return targets;
}

/** Every selected `(object, instance, volume)` triple, deduplicated in scene order. */
export function selectedVolumeTriples(
  scene: Scene,
  selection: readonly FilamentSelection[],
): [number, number, number][] {
  const seen = new Set<string>();
  const triples: [number, number, number][] = [];
  for (const target of selection) {
    const objectIndex = scene.objects.findIndex(({ id }) => id === target.object);
    if (objectIndex < 0) continue;
    const object = scene.objects[objectIndex];
    const instances = target.instance !== undefined ? [target.instance] : object.instances.map((_, index) => index);
    const volumes =
      target.volume !== undefined
        ? [object.volumes.findIndex(({ id }) => id === target.volume)]
        : object.volumes.map((_, index) => index);
    for (const instance of instances) {
      if (instance < 0 || instance >= object.instances.length) continue;
      for (const volume of volumes) {
        if (volume < 0 || volume >= object.volumes.length) continue;
        const key = `${objectIndex}:${instance}:${volume}`;
        if (seen.has(key)) continue;
        seen.add(key);
        triples.push([objectIndex, instance, volume]);
      }
    }
  }
  return triples;
}

/** The number of distinct volume rows a selection covers (`Selection::m_list.size()`). */
export function selectedVolumeCount(scene: Scene, selection: readonly FilamentSelection[]): number {
  return selectedVolumeTriples(scene, selection).length;
}

function currentSelection() {
  const { scene, filamentSelection } = useApp.getState();
  return { scene, filamentSelection };
}

export type SelectionOrigin = "canvas" | "list";
let selectionOrigin: SelectionOrigin = "canvas";
export const getSelectionOrigin = () => selectionOrigin;
export const setSelectionOrigin = (origin: SelectionOrigin) => {
  selectionOrigin = origin;
};

export function selectTargets(targets: FilamentSelection[], active = targets.at(-1)) {
  setSelectionOrigin("canvas");
  setSelectionMode(targets.some((target) => target.volume !== undefined) ? "volume" : "instance");
  useApp.setState({
    selectedObject: active?.object ?? null,
    selectedInstance: active?.instance ?? null,
    filamentSelection: targets,
    optionJump: null,
  });
}

/** Plater.cpp:10272-10290: after a load that adds objects (not a project), every added object is selected with the first as the active one. */
export function loadedObjectsSelection(objects: readonly { id: number }[]) {
  return {
    selectedObject: objects[0]?.id ?? null,
    selectedInstance: null,
    filamentSelection: objects.map(({ id }) => ({ object: id })),
  };
}

export function canSelectAll(state: Pick<AppState, "plater" | "scene"> = useApp.getState()) {
  return state.plater !== null && (state.scene?.objects.length ?? 0) > 0;
}

export function canDeselect(state: Pick<AppState, "plater" | "filamentSelection"> = useApp.getState()) {
  return state.plater !== null && state.filamentSelection.length > 0;
}

/** Plate menu "Select All" / Ctrl+A: `Selection::add_curr_plate` (`Selection.cpp:477-494`). */
export function selectCurrentPlateAll() {
  const { scene } = currentSelection();
  const { currentPlate } = useApp.getState();
  if (!scene) return;
  const targets = plateTargets(scene, currentPlate);
  if (targets.length === 0) return;
  takeSnapshot("Selection-Add Curr Plate All!");
  selectTargets(targets);
}

/** Plate menu "Select All Plates" / Ctrl+Shift+A: `Selection::add_all` (`Selection.cpp:685-715`). */
export function selectAllPlates() {
  const { scene, filamentSelection } = currentSelection();
  if (!scene) return;
  const total = scene.objects.reduce((count, object) => count + object.volumes.length * object.instances.length, 0);
  if (total === 0 || selectedVolumeCount(scene, filamentSelection) === total) return;
  takeSnapshot("Selection-Add All!");
  selectTargets(scene.objects.map(({ id }) => ({ object: id })));
}

/** Edit menu "Deselect All" / Esc: `Selection::remove_all` (`Selection.cpp:717-730`). */
export function deselectAll() {
  setSelectionMode("instance");
  const { filamentSelection } = currentSelection();
  const { objectInfoLoad } = useApp.getState();
  if (filamentSelection.length === 0 && objectInfoLoad === null) return;
  if (filamentSelection.length > 0) takeSnapshot("Selection-Remove All!");
  useApp.setState({
    selectedObject: null,
    selectedInstance: null,
    filamentSelection: [],
    objectInfoLoad: null,
    optionJump: null,
  });
}
