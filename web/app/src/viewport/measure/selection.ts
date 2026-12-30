import type { Scene } from "@ares-slicer/wasm";
import type { FilamentSelection } from "../../state/filamentAssignment";

export type MeasureTarget = { object: number; instance: number; volume: number; part: boolean };

/** The selected volumes (`GLGizmoMeasure::on_is_activable`: `selection.get_volume_idxs()`). */
export function measureTargets(scene: Scene | null, selection: readonly FilamentSelection[]): MeasureTarget[] {
  if (!scene) return [];
  const targets: MeasureTarget[] = [];
  for (const item of selection) {
    const objectIndex = scene.objects.findIndex(({ id }) => id === item.object);
    if (objectIndex < 0) continue;
    const object = scene.objects[objectIndex];
    const volumes =
      item.volume === undefined
        ? object.volumes.map((_, index) => index)
        : object.volumes.flatMap((volume, index) => (volume.id === item.volume ? [index] : []));
    const instances = item.instance === undefined ? object.instances.map((_, index) => index) : [item.instance];
    for (const instance of instances) {
      if (instance < 0 || instance >= object.instances.length) continue;
      for (const volume of volumes)
        targets.push({ object: objectIndex, instance, volume, part: item.volume !== undefined });
    }
  }
  return targets;
}

export function targetTriples(targets: readonly MeasureTarget[]): number[] {
  return targets.flatMap(({ object, instance, volume }) => [object, instance, volume]);
}

/** Object rows scale whole instances; part rows (entries with a volume) use Volume mode. */
export function measureSelectionMode(targets: readonly MeasureTarget[]): "instance" | "volume" {
  return targets.length > 0 && targets.every((target) => target.part) ? "volume" : "instance";
}
