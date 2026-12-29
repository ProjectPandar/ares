import type { SceneObject } from "@ares-slicer/wasm";

/**
 * `can_increase_instances` / `can_decrease_instances` (Plater.cpp:15097-15118): "Add instance" needs
 * every instance printable, "Remove instance" more than one instance.
 */
export function instanceEdits(object: SceneObject | undefined): { add: boolean; remove: boolean } {
  return {
    add: !!object && object.instances.every((instance) => instance.printable),
    remove: !!object && object.instances.length > 1,
  };
}
