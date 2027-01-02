import type { PlaterEditScene, PlaterSession, Scene } from "@ares-slicer/wasm";
import { applyLayout } from "./plates";
import { keepPaintingAfterMeshChange } from "./persistence";
import { useApp } from "./store";
import { discardSnapshot, structuralEdit, takeSnapshot } from "./undoRedo";

/** Applies an edit that may replace meshes or volumes from the scene already in its reply. */
export function applyRefreshed(plater: PlaterSession, edit: PlaterEditScene, currentPlate: number): Scene | null {
  if (useApp.getState().plater !== plater) return null;
  applyLayout(edit.layout, currentPlate, edit.scene.objects, edit.scene);
  return edit.scene;
}

function askSplitAutoDrop(): Promise<boolean> {
  return new Promise((resolve) => {
    useApp.setState({
      splitAutoDropPrompt: (keepZ) => {
        useApp.setState({ splitAutoDropPrompt: null });
        resolve(keepZ);
      },
    });
  });
}

/** `Plater::priv::split_object` (`Plater.cpp:10987-11045`): split into one object per part/shell. */
export async function splitToObjects(object: number) {
  const { plater, currentPlate, scene } = useApp.getState();
  if (!plater || !scene) return;
  const source = scene.objects[object];
  const previous = new Set(scene.objects.map(({ id }) => id));
  let snapshot = false;
  try {
    let keepZ = false;
    if (source?.instances.every(({ auto_drop }) => auto_drop)) {
      if (await plater.wouldSplitLeaveFloatingParts(object)) keepZ = await askSplitAutoDrop();
    }
    if (useApp.getState().plater !== plater) return;
    takeSnapshot("Split to Objects");
    snapshot = true;
    const edit = await structuralEdit(plater.splitToObjects(object, keepZ, keepPaintingAfterMeshChange()));
    const refreshed = applyRefreshed(plater, edit, currentPlate);
    if (!refreshed) return;
    // Plater selects the newly loaded objects (`Plater.cpp:11043-11046`).
    const created = refreshed.objects.filter(({ id }) => !previous.has(id)).map(({ id }) => ({ object: id }));
    useApp.setState({
      selectedObject: created[0]?.object ?? null,
      selectedInstance: null,
      filamentSelection: created,
    });
  } catch (error) {
    if (snapshot) await discardSnapshot();
    if (useApp.getState().plater === plater)
      useApp.setState({ splitMessage: error instanceof Error ? error.message : String(error) });
  }
}

/** `ObjectList::split` (`GUI_ObjectList.cpp:3075-3128`): split a model part into its shells. */
export async function splitToParts(object: number, volume: number) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  takeSnapshot("Split to parts");
  try {
    const edit = await structuralEdit(plater.splitToParts(object, volume, keepPaintingAfterMeshChange()));
    if (!applyRefreshed(plater, edit, currentPlate)) return;
    useApp.setState({ selectedInstance: null, filamentSelection: [] });
  } catch (error) {
    await discardSnapshot();
    if (useApp.getState().plater === plater)
      useApp.setState({ splitMessage: error instanceof Error ? error.message : String(error) });
  }
}
