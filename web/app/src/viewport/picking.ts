import * as THREE from "three";
import type { PlateIconAction } from "./plateIcons";

type PickTarget =
  { object: number; volume: number; instance: number } | { plate: number; icon?: PlateIconAction } | null;

/** The object/volume, plate surface or plate icon under a pointer event on `canvas`, or `null`. */
function pick(
  canvas: HTMLCanvasElement,
  camera: THREE.Camera,
  models: THREE.Object3D,
  plates: () => THREE.Object3D[],
  event: MouseEvent | PointerEvent,
  visible?: (point: THREE.Vector3) => boolean,
): PickTarget {
  const rect = canvas.getBoundingClientRect();
  const pointer = new THREE.Vector2(
    ((event.clientX - rect.left) / rect.width) * 2 - 1,
    -((event.clientY - rect.top) / rect.height) * 2 + 1,
  );
  const raycaster = new THREE.Raycaster();
  raycaster.setFromCamera(pointer, camera);
  const objectHit = raycaster.intersectObject(models, true).find((candidate) => !visible || visible(candidate.point));
  const roots = plates();
  // SceneRaycaster.cpp:222: Picking tests the bed only while Camera::is_looking_downward
  // (Camera.hpp:174: forward z < 0).
  const plateHit =
    roots.length > 0 && camera.getWorldDirection(new THREE.Vector3()).z < 0
      ? raycaster.intersectObjects(roots, true).find((hit) => hit.object.userData.plateIndex !== undefined)
      : undefined;
  if (plateHit && (!objectHit || plateHit.distance < objectHit.distance)) {
    const icon = plateHit.object.userData.plateIcon as PlateIconAction | undefined;
    return { plate: plateHit.object.userData.plateIndex as number, ...(icon ? { icon } : {}) };
  }
  return objectHit
    ? {
        object: objectHit.object.userData.objectId as number,
        volume: objectHit.object.userData.volumeId as number,
        instance: (objectHit.object.parent?.userData.ref as { instance?: number } | undefined)?.instance ?? 0,
      }
    : null;
}

/**
 * A click without a drag picks the object under it: the left button `onPick`, the right button
 * `onContextPick` at its client position where instances can be edited (GLCanvas3D::on_mouse).
 * A left click on a plate bed selects the plate (`GLCanvas3D.cpp:5532-5539`), and a click on a
 * plate icon runs that icon's action (`Plater::select_plate_by_hover_id`, `Plater.cpp:23414-23620`).
 * While layers editing is enabled, a canvas click neither selects a plate nor clears the selection
 * (`:5524,5532,5541`).
 */
export function attachPicking(
  canvas: HTMLCanvasElement,
  camera: THREE.Camera,
  models: THREE.Object3D,
  plates: () => THREE.Object3D[],
  handlers: {
    onPick: (target: { object: number; volume: number } | null) => void;
    onPickPlate?: (plate: number) => void;
    onPlateIcon?: (plate: number, action: PlateIconAction) => void;
    onPlateIconHover?: (hover: { plate: number; action: PlateIconAction } | null, at?: [number, number]) => void;
    onContextPick: (target: { object: number; volume: number; instance: number } | null, at: [number, number]) => void;
    onDoublePick?: (target: { object: number; volume: number } | null) => void;
    layerEditing?: () => boolean;
    visible?: (point: THREE.Vector3) => boolean;
  },
  signal: AbortSignal,
) {
  let down: { x: number; y: number } | null = null;
  canvas.addEventListener(
    "pointerdown",
    (event) => {
      down = { x: event.clientX, y: event.clientY };
    },
    { signal },
  );
  canvas.addEventListener(
    "pointermove",
    (event) => {
      if (!handlers.onPlateIconHover || event.buttons !== 0) return;
      const target = pick(canvas, camera, models, plates, event);
      const icon = target && "plate" in target && target.icon ? { plate: target.plate, action: target.icon } : null;
      handlers.onPlateIconHover(icon, [event.clientX, event.clientY]);
    },
    { signal },
  );
  canvas.addEventListener("pointerleave", () => handlers.onPlateIconHover?.(null), { signal });
  canvas.addEventListener(
    "pointerup",
    (event) => {
      const start = down;
      down = null;
      if (!start || Math.hypot(event.clientX - start.x, event.clientY - start.y) > 4) return;
      const editing = handlers.layerEditing?.() ?? false;
      const target = pick(canvas, camera, models, plates, event, handlers.visible);
      if (event.button === 0) {
        if (editing) {
          if (target && "object" in target) handlers.onPick({ object: target.object, volume: target.volume });
        } else if (target && "plate" in target && target.icon) handlers.onPlateIcon?.(target.plate, target.icon);
        else if (target && "plate" in target) handlers.onPickPlate?.(target.plate);
        else handlers.onPick(target && "object" in target ? { object: target.object, volume: target.volume } : null);
      } else if (event.button === 2 && !editing) {
        handlers.onContextPick(
          target && "object" in target
            ? { object: target.object, volume: target.volume, instance: target.instance }
            : null,
          [event.clientX, event.clientY],
        );
      }
    },
    { signal },
  );
  canvas.addEventListener(
    "dblclick",
    (event) => {
      if (!handlers.onDoublePick) return;
      const target = pick(canvas, camera, models, plates, event);
      handlers.onDoublePick(target && "object" in target ? { object: target.object, volume: target.volume } : null);
    },
    { signal },
  );
  canvas.addEventListener("contextmenu", (event) => event.preventDefault(), { signal });
}
