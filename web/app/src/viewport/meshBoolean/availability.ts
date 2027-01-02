import type { Scene } from "@ares-slicer/wasm";
import type { FilamentSelection } from "../../state/filamentAssignment";
import { selectedVolumeTriples } from "../../state/selection";

/** `GLGizmoMeshBoolean::on_is_activable` (`GLGizmoMeshBoolean.cpp:143-146`): one full copy, >1 volumes. */
export function meshBooleanFullCopy(
  scene: Scene | null,
  selection: readonly FilamentSelection[],
): { object: number } | null {
  if (!scene || selection.length === 0) return null;
  const triples = selectedVolumeTriples(scene, selection);
  if (triples.length === 0) return null;
  const [object, instance] = triples[0];
  if (!triples.every(([candidate, copy]) => candidate === object && copy === instance)) return null;
  const item = scene.objects[object];
  if (!item || item.volumes.length <= 1) return null;
  const volumes = new Set(triples.map(([, , volume]) => volume));
  return volumes.size === item.volumes.length ? { object } : null;
}
