import type { PlaterLayout, PlaterSession } from "@ares-slicer/wasm";
import { applyLayout } from "./plates";
import { useApp } from "./store";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

/** Applies an edit that may replace meshes or volumes: refresh the full scene, then lay out. */
export async function applyRefreshed(plater: PlaterSession, layout: PlaterLayout, currentPlate: number) {
  const refreshed = await plater.scene();
  if (useApp.getState().plater !== plater) return null;
  applyLayout(layout, currentPlate, refreshed.objects, refreshed);
  return refreshed;
}

/** `Plater::priv::split_object` (`Plater.cpp:10987-11045`): split into one object per part/shell. */
export async function splitToObjects(object: number) {
  const { plater, currentPlate, scene } = useApp.getState();
  if (!plater || !scene) return;
  const previous = new Set(scene.objects.map(({ id }) => id));
  takeSnapshot("Split to Objects");
  try {
    const layout = await plater.splitToObjects(object);
    const refreshed = await applyRefreshed(plater, layout, currentPlate);
    if (!refreshed) return;
    // Plater selects the newly loaded objects (`Plater.cpp:11043-11046`).
    const created = refreshed.objects.filter(({ id }) => !previous.has(id)).map(({ id }) => ({ object: id }));
    useApp.setState({
      selectedObject: created[0]?.object ?? null,
      selectedInstance: null,
      filamentSelection: created,
    });
  } catch {
    await discardSnapshot();
  }
}

/** `ObjectList::split` (`GUI_ObjectList.cpp:3075-3128`): split a model part into its shells. */
export async function splitToParts(object: number, volume: number) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  takeSnapshot("Split to parts");
  try {
    const layout = await plater.splitToParts(object, volume);
    if (!(await applyRefreshed(plater, layout, currentPlate))) return;
    useApp.setState({ selectedInstance: null, filamentSelection: [] });
  } catch {
    await discardSnapshot();
  }
}
