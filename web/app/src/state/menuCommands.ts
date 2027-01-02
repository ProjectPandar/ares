/** Object/part/plate rename, Order By and cut-info invalidation. */
import type { PlaterLayout, PlaterSession, Scene } from "@ares-slicer/wasm";
import { startSlice } from "./actions";
import { refuseWhenGizmoOpen } from "./toolbarConflict";
import { applyLayout, applyLayoutKeepingSlices, applyReorderedLayout, dropPlateSlice } from "./plates";
import { applyRefreshed } from "./platerOps";
import { useApp } from "./store";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

/** `ObjectList::split_instances` (`GUI_ObjectList.cpp:6395-6416`). */
export async function splitInstances(object: number, instances: readonly number[]) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  takeSnapshot("Instances to Separated Objects");
  try {
    const layout = await plater.splitInstances(object, instances);
    if (useApp.getState().plater !== plater) return;
    if (!(await applyRefreshed(plater, layout, currentPlate))) return;
    useApp.setState({ selectedObject: null, selectedInstance: null, filamentSelection: [] });
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

/** `Plater::has_illegal_filename_characters` (`Plater.cpp:428-436`). */
export const ILLEGAL_NAME_CHARACTERS = /[<>:/\\|?*"]/;
export const ILLEGAL_NAME_MESSAGE = 'Invalid name, the following characters are not allowed: <>:/\\|?*"';

export function hasIllegalNameCharacters(name: string) {
  return ILLEGAL_NAME_CHARACTERS.test(name);
}

export async function renameObject(object: number, name: string) {
  const { plater, scene, currentPlate } = useApp.getState();
  if (!plater || !scene || scene.objects[object]?.name === name) return;
  takeSnapshot("Rename Object");
  try {
    const layout = await plater.renameObject(object, name);
    if (useApp.getState().plater !== plater) return;
    await applyRefreshed(plater, layout, currentPlate);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

export async function renamePart(object: number, volumeId: number, name: string) {
  const { plater, scene, currentPlate } = useApp.getState();
  if (!plater || !scene) return;
  const volume = scene.objects[object]?.volumes.findIndex(({ id }) => id === volumeId) ?? -1;
  if (volume < 0 || scene.objects[object].volumes[volume].name === name) return;
  takeSnapshot("Rename Part");
  try {
    const layout = await plater.renamePart(object, volume, name);
    if (useApp.getState().plater !== plater) return;
    await applyRefreshed(plater, layout, currentPlate);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

export async function renamePlate(plate: number, name: string) {
  const { plater, scene, currentPlate } = useApp.getState();
  if (!plater || !scene || (scene.plates[plate]?.name ?? "") === name) return false;
  takeSnapshot("Rename Plate");
  try {
    const layout = await plater.renamePlate(plate, name);
    if (useApp.getState().plater !== plater) return false;
    const invalidates = await plater.usesPlateName();
    if (useApp.getState().plater !== plater) return false;
    const wasValid = plate in useApp.getState().plateSlices;
    applyLayoutKeepingSlices(layout, currentPlate);
    if (invalidates) {
      dropPlateSlice(plate);
      if (wasValid && plate === currentPlate) void startSlice("plate");
    }
    return true;
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

/** The list order: every object with its parts. */
const listOrder = ({ objects }: Scene) =>
  objects.map(({ id, volumes }) => [id, ...volumes.map((volume) => volume.id)].join()).join(";");

export async function reorder(move: (plater: PlaterSession) => Promise<PlaterLayout>, plate?: number) {
  const { plater, scene, currentPlate } = useApp.getState();
  if (!plater || !scene) return;
  const before = listOrder(scene);
  takeSnapshot("Object order changed");
  try {
    const layout = await move(plater);
    const refreshed = await plater.scene();
    if (useApp.getState().plater !== plater) return;
    if (listOrder(refreshed) === before) {
      await discardSnapshot();
      return;
    }
    if (plate === undefined) applyLayout(layout, currentPlate, refreshed.objects, refreshed);
    else applyReorderedLayout(layout, currentPlate, refreshed, plate);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

export async function orderObjects(order: "name" | "filament" | "height" | "size", allPlates: boolean) {
  if (refuseWhenGizmoOpen()) return;
  const plate = allPlates ? undefined : useApp.getState().currentPlate;
  await reorder((plater) => plater.orderObjects(order, allPlates), plate);
}

export async function invalidateCut(object: number) {
  const { plater, scene, currentPlate } = useApp.getState();
  if (!plater || !scene || scene.objects[object]?.isCut !== true) return;
  takeSnapshot("Invalidate cut info");
  try {
    const layout = await plater.invalidateCut(object);
    if (useApp.getState().plater !== plater) return;
    await applyRefreshed(plater, layout, currentPlate);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

export async function deleteAllConnectors(object: number) {
  const { plater, scene, currentPlate } = useApp.getState();
  if (!plater || !scene || scene.objects[object]?.isCut !== true) return;
  takeSnapshot("Delete all connectors");
  try {
    const layout = await plater.deleteAllConnectors(object);
    if (useApp.getState().plater !== plater) return;
    await applyRefreshed(plater, layout, currentPlate);
    useApp.setState({ selectedObject: null, selectedInstance: null, filamentSelection: [] });
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

/** `ObjectList::split_instances` (`GUI_ObjectList.cpp:6395-6416`): one snapshot, selection clears. */
export async function separateInstances(object: number, instances: readonly number[]) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater || instances.length === 0) return;
  takeSnapshot("Instances to Separated Objects");
  try {
    const layout = await plater.splitInstances(object, instances);
    const refreshed = await plater.scene();
    if (useApp.getState().plater !== plater) return;
    useApp.setState({ selectedObject: null, selectedInstance: null, filamentSelection: [] });
    applyLayout(layout, currentPlate, refreshed.objects, refreshed);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}
