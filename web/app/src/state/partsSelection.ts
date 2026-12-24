import type { Scene } from "@ares-slicer/wasm";
import type { FilamentSelection } from "./filamentAssignment";

/** Selected volumes of one object, in the form the parts-mode core operations take. */
export interface PartsSelection {
  object: number;
  instance: number;
  volumes: number[];
  mode: "instance" | "volume";
  /** Movable part count used by `can_align` / `can_distribute` (`GLGizmoAlignment.cpp:533-542`). */
  count: number;
  /** `get_selected_part_volumes` refuses a cut object (`GLGizmoAlignment.cpp:640-642`). */
  disabled: boolean;
}

/**
 * Derives the parts selection from the object list selection (`GLGizmoAlignment.cpp:627-751`):
 * selected volume rows are Volume mode; a single object/instance row with one selected instance
 * is Instance mode, whose movable parts are its model parts.
 */
export function partsSelection(scene: Scene | null, targets: readonly FilamentSelection[]): PartsSelection | null {
  if (!scene || targets.length === 0) return null;
  const objectId = targets[0].object;
  if (targets.some((target) => target.object !== objectId)) return null;
  const objectIndex = scene.objects.findIndex(({ id }) => id === objectId);
  if (objectIndex < 0) return null;
  const object = scene.objects[objectIndex];
  const volumeTargets = targets.filter((target) => target.volume !== undefined);
  if (volumeTargets.length > 0) {
    if (volumeTargets.length !== targets.length) return null;
    const instances = new Set(targets.map((target) => target.instance ?? 0));
    if (instances.size !== 1) return null;
    const [instance] = instances;
    if (instance < 0 || instance >= object.instances.length) return null;
    const volumes = [
      ...new Set(
        volumeTargets
          .map((target) => object.volumes.findIndex(({ id }) => id === target.volume))
          .filter((index) => index >= 0),
      ),
    ].sort((a, b) => a - b);
    if (volumes.length === 0) return null;
    return {
      object: objectIndex,
      instance,
      volumes,
      mode: "volume",
      count: volumes.length,
      disabled: object.isCut === true,
    };
  }
  if (targets.length !== 1) return null;
  const target = targets[0];
  const instance = target.instance !== undefined ? target.instance : object.instances.length === 1 ? 0 : -1;
  if (instance < 0 || instance >= object.instances.length) return null;
  return {
    object: objectIndex,
    instance,
    volumes: object.volumes.map((_, index) => index),
    mode: "instance",
    count: object.volumes.filter(({ type }) => type === "ModelPart").length,
    disabled: object.isCut === true,
  };
}
