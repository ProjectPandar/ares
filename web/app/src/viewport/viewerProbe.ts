import type { Scene, SceneInstance } from "@ares-slicer/wasm";

/** Enables E2E FNV-1a viewer probes only under WebDriver automation or explicit `?probes=1`. */
export function viewerProbesEnabled(): boolean {
  const param = new URLSearchParams(window.location.search).get("probes");
  if (param === "1") return true;
  if (param === "0") return false;
  return navigator.webdriver === true;
}

/**
 * The instances the canvas draws: per object in scene order its name and each instance's printable
 * flag and column-major matrix, and per plate its `[object, instance]` positions in that order.
 */
export function instancesProbe(scene: Scene | null) {
  if (!scene) return undefined;
  const objects = scene.objects.map(({ name, instances }) => ({
    name,
    instances: instances.map(({ printable, matrix }) => ({ printable, matrix })),
  }));
  const position = ([objectId, instanceId]: readonly number[]) => {
    const at = (instances: SceneInstance[]) =>
      instances.findIndex(({ id }) => id[0] === objectId && id[1] === instanceId);
    const object = scene.objects.findIndex(({ instances }) => at(instances) >= 0);
    return [object, at(scene.objects[object].instances)];
  };
  return JSON.stringify({
    objects,
    plates: scene.plates.map((plate) => plate.instances.map(position)),
    wipeTower: scene.wipeTower,
  });
}
