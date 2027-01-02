import type { Scene } from "@ares-slicer/wasm";
import type { GizmoMode } from "../viewport/gizmos";
import { measureTargets } from "../viewport/measure/selection";
import { cutAvailability } from "./cutOps";
import { meshBooleanFullCopy } from "../viewport/meshBoolean/availability";
import { activeFilamentNames, type FilamentSelection } from "./filamentAssignment";
import type { AppState } from "./store";

const targets = ({ filamentSelection, selectedObject, selectedInstance }: AppState): readonly FilamentSelection[] =>
  filamentSelection.length > 0 || selectedObject === null
    ? filamentSelection
    : [selectedInstance === null ? { object: selectedObject } : { object: selectedObject, instance: selectedInstance }];

/** `Selection::is_single_full_instance`: every part of exactly one copy of one object. */
function singleFullInstance(scene: Scene, selection: readonly FilamentSelection[]) {
  const object = scene.objects.find(({ id }) => id === selection[0]?.object);
  if (!object || selection.some((target) => target.object !== object.id)) return false;
  const copies = new Set(selection.flatMap(({ instance }) => instance ?? object.instances.map((_, index) => index)));
  const parts = new Set(selection.flatMap(({ volume }) => volume ?? object.volumes.map(({ id }) => id)));
  return copies.size === 1 && parts.size === object.volumes.length;
}

/** In the assembly view both tools need the explosion ratio 1 (`GLGizmoMeasure.cpp:548-562`, `GLGizmoAssembly.cpp:62-78`). */
const unexploded = ({ assembleView, assembleExplosionRatio }: AppState) =>
  !assembleView || Math.abs(assembleExplosionRatio - 1) < 1e-2;

/** `on_is_activable` of each tool; `GLGizmosManager` asks it for the button and for the key. */
export function gizmoActivable(state: AppState, mode: GizmoMode): boolean {
  const { scene, presetSelection, selectedObject, filamentSelection } = state;
  if (!scene) return false;
  const selection = targets(state);
  switch (mode) {
    case "emboss":
    case "svg":
      return true;
    case "move": // GLGizmoMove.cpp:106
    case "rotate": // GLGizmoRotate.cpp:651
    case "scale": // GLGizmoScale.cpp:180
      return selection.length > 0;
    case "flatten": // GLGizmoFlatten.cpp:96
    case "supportPainting": // GLGizmoPainterBase.cpp:1163
    case "seamPainting":
    case "fuzzyPainting":
    case "brimEars": // GLGizmoBrimEars.cpp:837
      return singleFullInstance(scene, selection);
    case "mmuSegmentation": // GLGizmoMmuSegmentation.cpp:90-94
      return (
        activeFilamentNames(presetSelection, scene).length > 1 &&
        (singleFullInstance(scene, selection) ||
          (selection.length > 0 && selection.every(({ volume }) => volume !== undefined)))
      );
    case "cut": // GLGizmoCut.cpp:1696
      return cutAvailability(scene, selectedObject, filamentSelection) !== null;
    case "meshBoolean":
      return meshBooleanFullCopy(scene, filamentSelection) !== null;
    case "measure": // GLGizmoMeasure.cpp:548
      return unexploded(state) && measureTargets(scene, filamentSelection).length > 0;
    case "assemble": // GLGizmoAssembly.cpp:62
      return unexploded(state) && measureTargets(scene, filamentSelection).length >= 2;
  }
}
