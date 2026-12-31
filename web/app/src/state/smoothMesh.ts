import type { PlaterLayout, SceneObject } from "@ares-slicer/wasm";
import { applyRefreshed } from "./platerOps";
import { keepPaintingAfterMeshChange } from "./persistence";
import { confirmWarning } from "./confirmDialog";
import { takeSnapshot, discardSnapshot } from "./undoRedo";
import { showNotice } from "./unsavedChanges";
import { useApp } from "./store";

const FACE_LIMIT = 1_000_000;

/** `show_warning_dlg` message (`GUI_ObjectList.cpp:6622-6634`). */
export function smoothMeshWarning(name: string, isPart: boolean, faceCount: number) {
  if (faceCount <= FACE_LIMIT) return null;
  return `${isPart ? "Part" : "Object"} "${name}" will exceed 1 million faces after this subdivision, which may increase slicing time. Do you want to continue?`;
}

function faces(volume: { indexCount: number }) {
  return Math.floor(volume.indexCount / 3);
}

function targetFaces(object: SceneObject, volumeId?: number) {
  if (volumeId !== undefined) {
    const volume = object.volumes.find(({ id }) => id === volumeId);
    if (!volume) return null;
    return { name: volume.name, isPart: true, faces: faces(volume) };
  }
  const modelParts = object.volumes.filter(({ type }) => type === "ModelPart");
  return { name: object.name, isPart: false, faces: modelParts.reduce((sum, volume) => sum + faces(volume), 0) };
}

function busy() {
  const { plater, arranging, orienting, loadingFile, slice } = useApp.getState();
  return !plater || arranging || orienting || loadingFile || slice.status === "slicing";
}

/** `ObjectList::smooth_mesh` (`GUI_ObjectList.cpp:6608-6705`): one snapshot `smooth_mesh`. */
export async function smoothMesh(objectId: number, volumeId?: number) {
  if (busy()) return;
  const { plater, scene, currentPlate } = useApp.getState();
  if (!plater || !scene) return;
  const object = scene.objects.find(({ id }) => id === objectId);
  if (!object) return;
  const target = targetFaces(object, volumeId);
  if (!target) return;
  const warning = smoothMeshWarning(target.name, target.isPart, target.faces * 4);
  if (warning && !(await confirmWarning(warning))) return;
  takeSnapshot("smooth_mesh");
  try {
    const result = await plater.smoothMesh(objectId, volumeId ?? null, keepPaintingAfterMeshChange());
    if (useApp.getState().plater !== plater) return;
    if (!(await applyRefreshed(plater, result.layout as PlaterLayout, currentPlate))) return;
    if (result.notice) await showNotice("OrcaSlicer warning", result.notice);
  } catch (error) {
    await discardSnapshot();
    if (useApp.getState().plater === plater)
      await showNotice("OrcaSlicer warning", error instanceof Error ? error.message : String(error));
  }
}
