import type { Scene } from "@ares-slicer/wasm";
import type { FilamentSelection } from "./filamentAssignment";
import { applyLayout } from "./plates";
import { useApp } from "./store";
import { discardSnapshot, structuralEdit, takeSnapshot } from "./undoRedo";

/** `ObjectList::can_merge_to_multipart_object` (`GUI_ObjectList.cpp:3757-3776`). */
export function assembleAvailability(scene: Scene | null, targets: readonly FilamentSelection[]) {
  if (!scene || targets.length < 2 || targets.some((target) => target.volume !== undefined)) return false;
  return targets.every((target) => {
    const item = scene.objects.find(({ id }) => id === target.object);
    return item !== undefined && item.isCut !== true;
  });
}

/** `ObjectList::merge(true)`: one "Assemble" snapshot, merged object becomes the selection. */
export async function assembleSelection() {
  const state = useApp.getState();
  const { scene, filamentSelection, plater, currentPlate, slice } = state;
  if (!plater || !scene || slice.status === "slicing" || !assembleAvailability(scene, filamentSelection)) return;
  const objects: number[] = [];
  const instances: [number, number][] = [];
  for (const target of filamentSelection) {
    const index = scene.objects.findIndex(({ id }) => id === target.object);
    if (index < 0) continue;
    if (target.instance === undefined) {
      if (!objects.includes(index)) objects.push(index);
    } else {
      instances.push([index, target.instance]);
    }
  }
  const before = new Set(scene.objects.map(({ id }) => id));
  takeSnapshot("Assemble");
  try {
    const { layout, scene: refreshed } = await structuralEdit(plater.assemble(objects, instances));
    if (useApp.getState().plater !== plater) return;
    applyLayout(layout, currentPlate, refreshed.objects, refreshed);
    const created = refreshed.objects.filter(({ id }) => !before.has(id));
    useApp.setState({
      selectedObject: created.at(-1)?.id ?? null,
      selectedInstance: null,
      filamentSelection: created.map(({ id }) => ({ object: id })),
    });
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}
