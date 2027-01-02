import * as THREE from "three";
import type { PlateIconAction } from "./plateIcons";
import { cmdDown } from "../shell/keys";

type PickTarget =
  { object: number; volume: number; instance: number } | { plate: number; icon?: PlateIconAction } | null;
type GhostHit = { plate: number; head: number; filament: number | null; distance: number };
type PickResult = { target: PickTarget; ghost: GhostHit | null };

function visibleObject(object: THREE.Object3D): boolean {
  for (let node: THREE.Object3D | null = object; node; node = node.parent) if (!node.visible) return false;
  return true;
}

function pickGhost(raycaster: THREE.Raycaster, root: THREE.Object3D | null): GhostHit | null {
  if (!root || root.children.length === 0) return null;
  for (const hit of raycaster.intersectObject(root, true)) {
    if (!visibleObject(hit.object)) continue;
    let node: THREE.Object3D | null = hit.object;
    while (node && !node.userData.imexGhost) node = node.parent;
    const tag = node?.userData.imexGhost as { plate: number; head: number; filament: number | null } | undefined;
    if (tag) return { plate: tag.plate, head: tag.head, filament: tag.filament, distance: hit.distance };
  }
  return null;
}

/**
 * The object/volume, plate surface or plate icon under a pointer event on `canvas`, and the IMEX
 * ghost hit. A real object in front of a ghost wins (`GLCanvas3D.cpp:8283-8337`).
 */
function pick(
  canvas: HTMLCanvasElement,
  camera: THREE.Camera,
  models: THREE.Object3D,
  plates: () => THREE.Object3D[],
  ghosts: THREE.Object3D | null,
  event: MouseEvent | PointerEvent,
  visible?: (point: THREE.Vector3) => boolean,
): PickResult {
  const rect = canvas.getBoundingClientRect();
  const pointer = new THREE.Vector2(
    ((event.clientX - rect.left) / rect.width) * 2 - 1,
    -((event.clientY - rect.top) / rect.height) * 2 + 1,
  );
  const raycaster = new THREE.Raycaster();
  raycaster.setFromCamera(pointer, camera);
  const objectHit = raycaster
    .intersectObject(models, true)
    .find((candidate) => visibleObject(candidate.object) && (!visible || visible(candidate.point)));
  const roots = plates();
  // SceneRaycaster.cpp:222: Picking tests the bed only while Camera::is_looking_downward
  // (Camera.hpp:174: forward z < 0).
  const plateHit =
    roots.length > 0 && camera.getWorldDirection(new THREE.Vector3()).z < 0
      ? raycaster.intersectObjects(roots, true).find((hit) => hit.object.userData.plateIndex !== undefined)
      : undefined;
  const ghost = pickGhost(raycaster, ghosts);
  const plateIcon = plateHit?.object.userData.plateIcon as PlateIconAction | undefined;
  const ghostWins =
    ghost !== null &&
    (!objectHit || ghost.distance < objectHit.distance) &&
    (!plateHit || !plateIcon || ghost.distance < plateHit.distance);
  if (plateHit && (!objectHit || plateHit.distance < objectHit.distance)) {
    return {
      target: { plate: plateHit.object.userData.plateIndex as number, ...(plateIcon ? { icon: plateIcon } : {}) },
      ghost: ghostWins ? ghost : null,
    };
  }
  return {
    target: objectHit
      ? {
          object: objectHit.object.userData.objectId as number,
          volume: objectHit.object.userData.volumeId as number,
          instance: (objectHit.object.parent?.userData.ref as { instance?: number } | undefined)?.instance ?? 0,
        }
      : null,
    ghost: ghostWins ? ghost : null,
  };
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
    onPick: (
      target: { object: number; volume: number; instance: number } | null,
      keys: { toggle: boolean; alt: boolean; shift: boolean },
    ) => void;
    onVolumePick?: (objectId: number, volume: number) => void;
    onPickPlate?: (plate: number) => void;
    onPlateIcon?: (plate: number, action: PlateIconAction) => void;
    onPlateIconMenu?: (plate: number, at: [number, number]) => void;
    onPlateIconHover?: (hover: { plate: number; action: PlateIconAction } | null, at?: [number, number]) => void;
    onGhostHover?: (
      ghost: { plate: number; head: number; filament: number | null } | null,
      at?: [number, number],
    ) => void;
    onGhostClick?: (ghost: { plate: number; head: number }, at: [number, number]) => void;
    ghosts?: () => THREE.Object3D | null;
    ghostPickingEnabled?: () => boolean;
    onContextPick: (target: { object: number; volume: number; instance: number } | null, at: [number, number]) => void;
    onPlateContext?: (plate: number, at: [number, number]) => void;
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
      if (event.buttons !== 0) {
        handlers.onPlateIconHover?.(null);
        handlers.onGhostHover?.(null);
        return;
      }
      const enabled = handlers.ghostPickingEnabled?.() ?? true;
      const picked = pick(canvas, camera, models, plates, enabled ? (handlers.ghosts?.() ?? null) : null, event);
      if (picked.ghost) {
        handlers.onGhostHover?.(picked.ghost, [event.clientX, event.clientY]);
        handlers.onPlateIconHover?.(null);
        return;
      }
      handlers.onGhostHover?.(null);
      const target = picked.target;
      const icon = target && "plate" in target && target.icon ? { plate: target.plate, action: target.icon } : null;
      handlers.onPlateIconHover?.(icon, [event.clientX, event.clientY]);
    },
    { signal },
  );
  canvas.addEventListener(
    "pointerleave",
    () => {
      handlers.onPlateIconHover?.(null);
      handlers.onGhostHover?.(null);
    },
    { signal },
  );
  canvas.addEventListener(
    "pointerup",
    (event) => {
      const start = down;
      down = null;
      if (!start || Math.hypot(event.clientX - start.x, event.clientY - start.y) > 4) return;
      const editing = handlers.layerEditing?.() ?? false;
      const enabled = handlers.ghostPickingEnabled?.() ?? true;
      const picked = pick(
        canvas,
        camera,
        models,
        plates,
        event.button === 0 && !editing && enabled ? (handlers.ghosts?.() ?? null) : null,
        event,
        handlers.visible,
      );
      const target = picked.target;
      if (event.button === 0) {
        const keys = { toggle: cmdDown(event), alt: event.altKey, shift: event.shiftKey };
        if (editing) {
          if (target && "object" in target) {
            handlers.onPick(
              { object: target.object, volume: target.volume, instance: target.instance },
              { toggle: false, alt: false, shift: false },
            );
          }
        } else if (picked.ghost) {
          handlers.onGhostHover?.(null);
          handlers.onGhostClick?.(picked.ghost, [event.clientX, event.clientY]);
        } else if (target && "plate" in target && target.icon) handlers.onPlateIcon?.(target.plate, target.icon);
        else if (target && "plate" in target) handlers.onPickPlate?.(target.plate);
        else {
          if (target && "object" in target) handlers.onVolumePick?.(target.object, target.volume);
          handlers.onPick(target && "object" in target ? target : null, keys);
        }
      } else if (event.button === 2 && !editing) {
        if (target && "plate" in target && target.icon === "imexMode" && handlers.onPlateIconMenu) {
          handlers.onPlateIconMenu(target.plate, [event.clientX, event.clientY]);
        } else if (target && "plate" in target && handlers.onPlateContext) {
          handlers.onPlateContext(target.plate, [event.clientX, event.clientY]);
        } else {
          handlers.onContextPick(
            target && "object" in target
              ? { object: target.object, volume: target.volume, instance: target.instance }
              : null,
            [event.clientX, event.clientY],
          );
        }
      }
    },
    { signal },
  );
  canvas.addEventListener(
    "dblclick",
    (event) => {
      if (!handlers.onDoublePick) return;
      const picked = pick(canvas, camera, models, plates, handlers.ghosts?.() ?? null, event, handlers.visible);
      const target = picked.target;
      handlers.onDoublePick(target && "object" in target ? { object: target.object, volume: target.volume } : null);
    },
    { signal },
  );
  canvas.addEventListener(
    "contextmenu",
    (event) => {
      event.preventDefault();
      // A long press opens the right button's menu; the release that follows is no click. A tool that took the press
      // itself (painting) leaves `down` empty.
      if (event.pointerType !== "touch" || !down || handlers.layerEditing?.()) return;
      down = null;
      const { target } = pick(canvas, camera, models, plates, handlers.ghosts?.() ?? null, event, handlers.visible);
      handlers.onContextPick(
        target && "object" in target
          ? { object: target.object, volume: target.volume, instance: target.instance }
          : null,
        [event.clientX, event.clientY],
      );
    },
    { signal },
  );
}
