/** Object/part/plate rename, Order By and cut-info invalidation. */
import { slicePlate } from "./actions";
import { refuseWhenGizmoOpen } from "./toolbarConflict";
import { applyLayout, applyLayoutKeepingSlices } from "./plates";
import { applyRefreshed } from "./platerOps";
import { useApp } from "./store";
import { discardSnapshot, structuralEdit, takeSnapshot } from "./undoRedo";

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
    const edit = await structuralEdit(plater.renameObject(object, name));
    if (useApp.getState().plater !== plater) return;
    applyRefreshed(plater, edit, currentPlate);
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
    const edit = await structuralEdit(plater.renamePart(object, volume, name));
    if (useApp.getState().plater !== plater) return;
    applyRefreshed(plater, edit, currentPlate);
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
      useApp.setState(({ plateSlices, plateErrors, slice, currentPlate: current }) => {
        const { [plate]: _dropped, ...kept } = plateSlices;
        const { [plate]: _droppedError, ...errors } = plateErrors;
        const idle = current === plate && slice.status !== "slicing";
        return {
          plateSlices: kept,
          plateErrors: errors,
          ...(idle ? { slice: { status: "idle" as const } } : {}),
        };
      });
      if (wasValid && plate === currentPlate) void slicePlate();
    }
    return true;
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

export async function orderObjects(order: "name" | "filament" | "height" | "size", allPlates: boolean) {
  if (refuseWhenGizmoOpen()) return;
  const { plater, scene, currentPlate } = useApp.getState();
  if (!plater || !scene) return;
  const before = scene.objects.map(({ id }) => id);
  takeSnapshot("Object order changed");
  try {
    const { layout, scene: refreshed } = await structuralEdit(plater.orderObjects(order, allPlates));
    if (useApp.getState().plater !== plater) return;
    const changed =
      refreshed.objects.length !== before.length || refreshed.objects.some(({ id }, index) => id !== before[index]);
    if (!changed) {
      await discardSnapshot();
      return;
    }
    applyLayout(layout, currentPlate, refreshed.objects, refreshed);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

export async function invalidateCut(object: number) {
  const { plater, scene, currentPlate } = useApp.getState();
  if (!plater || !scene || scene.objects[object]?.isCut !== true) return;
  takeSnapshot("Invalidate cut info");
  try {
    const edit = await structuralEdit(plater.invalidateCut(object));
    if (useApp.getState().plater !== plater) return;
    applyRefreshed(plater, edit, currentPlate);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}
