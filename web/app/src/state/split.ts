import type { Scene } from "@ares-slicer/wasm";
import type { FilamentSelection } from "./filamentAssignment";

/** `ObjectList::is_splittable` (`GUI_ObjectList.cpp:3592, 3613-3638`) for one object-list target. */
export interface SplitAvailability {
  object: number;
  /** The volume index `ObjectList::get_volume_by_item` resolves, or -1. */
  volumeIndex: number;
  toObjects: boolean;
  toParts: boolean;
}

export function splitAvailability(
  scene: Scene | null,
  targets: readonly FilamentSelection[],
): SplitAvailability | null {
  if (!scene || targets.length !== 1) return null;
  const target = targets[0];
  const objectIndex = scene.objects.findIndex(({ id }) => id === target.object);
  if (objectIndex < 0) return null;
  const object = scene.objects[objectIndex];
  if (target.volume !== undefined) {
    const volumeIndex = object.volumes.findIndex(({ id }) => id === target.volume);
    return {
      object: objectIndex,
      volumeIndex,
      toObjects: false,
      toParts: volumeIndex >= 0 && object.volumes[volumeIndex].splittable,
    };
  }
  const first = object.volumes[0];
  return {
    object: objectIndex,
    volumeIndex: 0,
    toObjects: object.volumes.length > 1 || (first?.splittable ?? false),
    toParts: object.volumes.length === 1 && (first?.splittable ?? false),
  };
}
