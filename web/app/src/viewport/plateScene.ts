import type { Scene } from "@ares-slicer/wasm";
import type { ViewPreset } from "./camera";

/** GLCanvas3D::on_char with Ctrl/Cmd: 0 plate + zoom_to_bed, 1-6 axis views. */
export const VIEW_KEYS: Record<string, ViewPreset> = {
  "0": "plate",
  "1": "top",
  "2": "bottom",
  "3": "front",
  "4": "rear",
  "5": "left",
  "6": "right",
};

/** `scene` with the instances of plate `index` only. */
export function currentPlateScene(scene: Scene, index: number): Scene {
  const on = new Set(scene.plates[index]?.instances.map(([object, instance]) => `${object}:${instance}`));
  return {
    ...scene,
    objects: scene.objects.map((object) => ({
      ...object,
      instances: object.instances.filter(({ id: [objectId, instanceId] }) => on.has(`${objectId}:${instanceId}`)),
    })),
  };
}
