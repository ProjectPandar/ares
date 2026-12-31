import * as THREE from "three";

type PickTarget = { object: number; volume: number } | { plate: number } | null;

/** The object/volume or plate surface under a pointer event on `canvas`, or `null`. */
function pick(
  canvas: HTMLCanvasElement,
  camera: THREE.Camera,
  models: THREE.Object3D,
  plates: () => THREE.Object3D | null,
  event: PointerEvent,
): PickTarget {
  const rect = canvas.getBoundingClientRect();
  const pointer = new THREE.Vector2(
    ((event.clientX - rect.left) / rect.width) * 2 - 1,
    -((event.clientY - rect.top) / rect.height) * 2 + 1,
  );
  const raycaster = new THREE.Raycaster();
  raycaster.setFromCamera(pointer, camera);
  const objectHit = raycaster.intersectObject(models, true)[0];
  const bed = plates();
  // SceneRaycaster.cpp:222: Picking tests the bed only while Camera::is_looking_downward
  // (Camera.hpp:174: forward z < 0).
  const plateHit =
    bed && camera.getWorldDirection(new THREE.Vector3()).z < 0
      ? raycaster.intersectObject(bed, true).find((hit) => hit.object.userData.plateIndex !== undefined)
      : undefined;
  if (plateHit && (!objectHit || plateHit.distance < objectHit.distance))
    return { plate: plateHit.object.userData.plateIndex as number };
  return objectHit
    ? { object: objectHit.object.userData.objectId as number, volume: objectHit.object.userData.volumeId as number }
    : null;
}

/**
 * A click without a drag picks the object under it: the left button `onPick`, the right button
 * `onContextPick` at its client position where instances can be edited (GLCanvas3D::on_mouse).
 * A left click on a plate bed selects the plate (`GLCanvas3D.cpp:5532-5539`). While layers editing
 * is enabled, a canvas click neither selects a plate nor clears the selection (`:5524,5532,5541`).
 */
export function attachPicking(
  canvas: HTMLCanvasElement,
  camera: THREE.Camera,
  models: THREE.Object3D,
  plates: () => THREE.Object3D | null,
  handlers: {
    onPick: (objectId: number | null) => void;
    onPickPlate?: (plate: number) => void;
    onContextPick: (target: { object: number; volume: number } | null, at: [number, number]) => void;
    layerEditing?: () => boolean;
  },
  signal: AbortSignal,
) {
  let down: { x: number; y: number; pointerId: number } | null = null;
  const releasePointer = (pointerId: number) => {
    if (canvas.hasPointerCapture(pointerId)) canvas.releasePointerCapture(pointerId);
  };
  canvas.addEventListener(
    "pointerdown",
    (event) => {
      down = { x: event.clientX, y: event.clientY, pointerId: event.pointerId };
      canvas.setPointerCapture(event.pointerId);
    },
    { signal },
  );
  canvas.addEventListener(
    "pointerup",
    (event) => {
      const start = down;
      down = null;
      releasePointer(event.pointerId);
      if (!start || Math.hypot(event.clientX - start.x, event.clientY - start.y) > 4) return;
      const editing = handlers.layerEditing?.() ?? false;
      const target = pick(canvas, camera, models, plates, event);
      if (event.button === 0) {
        if (editing) {
          if (target && "object" in target) handlers.onPick(target.object);
        } else if (target && "plate" in target) handlers.onPickPlate?.(target.plate);
        else handlers.onPick(target?.object ?? null);
      } else if (event.button === 2 && !editing) {
        handlers.onContextPick(target && "object" in target ? target : null, [event.clientX, event.clientY]);
      }
    },
    { signal },
  );
  canvas.addEventListener(
    "pointercancel",
    (event) => {
      down = null;
      releasePointer(event.pointerId);
    },
    { signal },
  );
  canvas.addEventListener("contextmenu", (event) => event.preventDefault(), { signal });
}
