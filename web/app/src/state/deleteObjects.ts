import type { InstanceKey, PlaterLayout, PlaterSession } from "@ares-slicer/wasm";
import { applyRefreshed } from "./platerOps";
import { applyLayout, selectPlate } from "./plates";
import { useApp } from "./store";
import { takeSnapshot } from "./undoRedo";

/** The question of `Plater::priv::delete_object_from_model` (Plater.cpp:10755-10763); true is "Delete". */
function askCutDeletion(): Promise<boolean> {
  return new Promise((resolve) => {
    useApp.setState({
      cutDeletePrompt: (confirmed) => {
        useApp.setState({ cutDeletePrompt: null });
        resolve(confirmed);
      },
    });
  });
}

/**
 * Runs an edit that deletes the instances `keys` (`Selection::erase`, Selection.cpp:1893-1996); the
 * selection clears. A whole object of a cut is deleted only when the user agrees; false when not.
 */
export async function deleteInstances(
  keys: readonly InstanceKey[],
  run: (plater: PlaterSession) => Promise<PlaterLayout>,
  snapshot?: string,
): Promise<boolean> {
  const { plater, scene, currentPlate } = useApp.getState();
  const breaksCut = scene!.objects.some(
    ({ isCut, instances }, object) => isCut && keys.filter((key) => key[0] === object).length === instances.length,
  );
  if (breaksCut && !(await askCutDeletion())) return false;
  takeSnapshot(snapshot);
  const layout = await run(plater!);
  useApp.setState({ selectedObject: null, selectedInstance: null, filamentSelection: [] });
  // The other objects of the cut are plain objects now.
  if (breaksCut) await applyRefreshed(plater!, layout, currentPlate);
  else applyLayout(layout, currentPlate);
  return true;
}

/** "Delete" of one instance (Plater::remove_selected → ObjectList::del_subobject_from_object, GUI_ObjectList.cpp:2998-3073). */
export const deleteInstance = (object: number, instance: number) =>
  deleteInstances([[object, instance]], (plater) => plater.deleteInstance(object, instance));

/** The object menu's "Delete" (Plater::priv::delete_object_from_model, Plater.cpp:10750-10791). */
export const deleteObject = (object: number) =>
  deleteInstances(
    useApp.getState().scene!.objects[object].instances.map((_, instance) => [object, instance] as const),
    (plater) => plater.deleteObject(object),
  );

/** The plate menu's "Delete All" (Selection::remove_curr_plate, Selection.cpp:507-525) on plate `index`, made current first. */
export async function deletePlateObjects(index: number) {
  await selectPlate(index);
  const keys = await useApp.getState().plater!.plateInstances();
  await deleteInstances(keys, (plater) => plater.deletePlateObjects());
}
